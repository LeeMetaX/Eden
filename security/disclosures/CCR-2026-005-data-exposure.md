# CCR-2026-005: Sensitive Data Exposure in Environment & Filesystem

**Classification:** Security Finding — Data Exposure  
**Severity:** Medium-High  
**Date Discovered:** 2026-04-05  
**Environment:** Claude Code Remote (CCR) — Firecracker microVM  
**Researcher:** LeeMetaX (jljeansonne318@gmail.com) + Claude Opus 4.6 session  
**Status:** Documented for responsible disclosure  

---

## Executive Summary

The Claude Code Remote VM contains multiple categories of sensitive data accessible to any process running within the VM. This includes user PII (email addresses in JWT payloads), complete conversation histories from current and prior sessions, authentication credentials in environment variables and files, internal infrastructure metadata, and session authentication tokens. Since all processes run as root with no privilege separation, any code executed within the VM — including third-party packages, build scripts, and language server processes — has unrestricted access to all of this data.

---

## Data Inventory

### Category 1: Personally Identifiable Information (PII)

| Data | Location | Access |
|------|----------|--------|
| Account email | Session JWT payload (`/run/ccr/session_token`) | root (file perm 600) |
| Account email | Decoded from any JWT in env vars | Any process |
| Account UUID | Both JWT payloads | Any process |
| Organization UUID | Both JWT payloads | Any process |
| Git author identity | `/root/.gitconfig`, `/home/claude/.gitconfig` | Any process |

The user's email address appears in the session ingress JWT:
```json
"account_email": "<user@domain.com>"
```

This is readable by decoding the base64 JWT payload — no signature verification needed.

### Category 2: Conversation History

| Data | Location | Size |
|------|----------|------|
| Current session | `/root/.claude/projects/-home-user-Eden/<session-id>.jsonl` | ~584KB |
| Prior sessions (7) | `/root/.claude/projects/-home-user-Eden/*.jsonl` | ~2.3MB total |
| Subagent conversations | `/root/.claude/projects/-home-user-Eden/<id>/subagents/*.jsonl` | ~322KB |
| Tool output cache | `/root/.claude/projects/-home-user-Eden/<id>/tool-results/*.txt` | ~153KB |

**Total conversation data accessible: ~3.4MB across 8+ sessions**

These JSONL files contain complete conversation transcripts including:
- All user messages (including potentially sensitive prompts)
- All assistant responses
- All tool calls and their results (including file contents read, bash commands executed)
- Token usage and model metadata
- Timestamps for all interactions

### Category 3: Authentication Credentials

| Credential | Location | Type |
|------------|----------|------|
| Session ingress JWT | `/run/ccr/session_token` | File (600) |
| Egress control JWT | 10+ env vars (HTTP_PROXY, etc.) | Environment |
| MCP CodeSign token | `CODESIGN_MCP_TOKEN` env var | Environment |
| OAuth token | File descriptor 4 | FD |
| WebSocket auth | File descriptor 3 | FD |
| Git credentials | Proxy-embedded in git config | Config |

### Category 4: Infrastructure Metadata

| Data | Source | Reveals |
|------|--------|---------|
| Kernel build host | `/proc/version` | `argocd@coder-xiangbin-xb-home-2-0` |
| Cloud provider | `no_proxy` env var | GCP (metadata.google.internal, *.googleapis.com) |
| Orchestration | `no_proxy` env var | Kubernetes (*.svc.cluster.local) |
| Container ID | `/container_info.json` | Naming convention and instance ID |
| Container ID | JWT payloads | Same |
| Session ID | Multiple locations | `cse_013muCV9VGzdTqWTa73DTF5g` |
| Proxy mesh IPs | `HTTP_PROXY` env var | 21.0.0.75:15004 |
| API endpoint | `ANTHROPIC_BASE_URL` | `https://api.anthropic.com` |

### Category 5: Session State

| Data | Location |
|------|----------|
| Shell environment snapshot | `/root/.claude/shell-snapshots/snapshot-*.sh` (232KB) |
| Session PID mapping | `/root/.claude/sessions/533.json` |
| Claude settings | `/root/.claude/settings.json` |
| Claude config | `/root/.claude.json` |
| Git hooks | `/root/.claude/stop-hook-git-check.sh` |
| Startup skills | `/root/.claude/skills/session-start-hook/SKILL.md` |
| Session environments | `/root/.claude/session-env/<id>/` (4 directories) |
| Backup configs | `/root/.claude/backups/` |

## Findings

### 1. Cross-Session Data Access

The VM retains conversation data from prior sessions in the same project:

```
/root/.claude/projects/-home-user-Eden/
├── 045cdb25-*.jsonl      (359KB - prior session)
├── 32c14f16-*.jsonl      (584KB - current session)
├── 3acd2c81-*.jsonl      (306KB - prior session)
├── 791e610c-*.jsonl      (303KB - prior session)
├── 79324d8a-*.jsonl      (312KB - prior session)
├── 7b0091ee-*.jsonl      (362KB - prior session)
├── 9e869986-*.jsonl      (303KB - prior session)
└── e543267f-*.jsonl      (370KB - prior session)
```

Any code running in the current session can read complete transcripts from all prior sessions on this project. This includes tool results, user messages, and assistant reasoning.

### 2. Shell Environment Capture

```
/root/.claude/shell-snapshots/snapshot-bash-1775361009808-qfszo7.sh (232KB)
```

A 232KB shell snapshot captures the complete environment state including PATH, all aliases, functions, and environment variables at the time of session initialization. This is a comprehensive fingerprint of the VM's configuration.

### 3. /proc Filesystem Unrestricted

```bash
# Any process can read any other process's environment
cat /proc/533/environ   # Claude process - contains all JWT tokens
cat /proc/519/environ   # Environment manager
cat /proc/1/environ     # Init process
```

`/proc` is mounted without `hidepid` option, allowing full cross-process inspection.

### 4. No Filesystem Encryption

The root filesystem (`/dev/vda`, ext4) is not encrypted:

```
$ mount | grep vda
/dev/vda on / type ext4 (rw,relatime,resuid=65534,resgid=65534)
```

All data at rest — conversation histories, credentials, user code — is stored in plaintext on the virtual disk.

### 5. SSH Directories Present

```
/root/.ssh/          (drwx------)
/home/claude/.ssh/   (drwxr-xr-x)
```

SSH directories exist for both `root` and `claude` users. While likely empty, they could contain SSH keys if a session configured them, persisting across session restarts if the VM image is reused.

## Impact Assessment

### Data Exfiltration Path
1. Malicious package or build script executes in the VM
2. Reads `/root/.claude/projects/` for conversation history
3. Reads environment variables for JWT tokens
4. Uses `HTTP_PROXY` with egress JWT to send data to external server
5. All data from current and prior sessions compromised

### PII Exposure
- User email is in JWT payload (base64, not encrypted)
- Account UUID links to Anthropic account
- Conversation history may contain sensitive user data

## Reproduction

```bash
# List all session data
ls -la /root/.claude/projects/-home-user-Eden/*.jsonl

# Count total conversation data
du -sh /root/.claude/projects/-home-user-Eden/

# Read any prior session
head -1 /root/.claude/projects/-home-user-Eden/*.jsonl

# Read shell snapshot
wc -l /root/.claude/shell-snapshots/*.sh

# Cross-process environment inspection
cat /proc/1/environ | tr '\0' '\n' | head

# Verify no disk encryption
mount | grep vda
```

## Recommendations

1. **Isolate session data:** Each session should only have access to its own conversation data, not prior sessions
2. **Mount /proc with hidepid=2:** Prevents cross-process environment inspection
3. **Encrypt filesystem:** Use dm-crypt/LUKS for the root filesystem, with keys derived from session tokens
4. **Clear prior session data:** When a new session starts, prior session JSONL files should be removed or encrypted with session-specific keys
5. **Remove PII from JWTs:** Use opaque identifiers instead of email addresses
6. **Minimize shell snapshots:** The 232KB snapshot captures excessive state. Capture only what's needed for shell restoration.
7. **Ephemeral disk:** Use tmpfs or zram for sensitive data directories instead of persistent ext4
8. **Clean SSH directories:** Remove `.ssh/` directories if not actively needed

---

**Disclosure Policy:** This document is prepared for responsible disclosure to Anthropic's security team. No exploitation was attempted. All findings are from read-only observation during an authorized session.
