# CCR Security Runbook — Remediation Plan

**Document:** Maintenance & Patch Plan  
**Version:** 1.0  
**Date:** 2026-04-05  
**Author:** LeeMetaX + Claude Opus 4.6  
**Scope:** Claude Code Remote (CCR) Firecracker microVM  

---

## Overview

This runbook provides step-by-step remediation for five security findings (CCR-2026-001 through CCR-2026-005) discovered during authorized exploration of the Claude Code Remote runtime environment. Each finding is tracked as a trouble ticket with priority, effort estimate, dependencies, and specific implementation steps.

All findings were re-validated on 2026-04-05 and confirmed active.

---

## Ticket Dashboard

| Ticket | Title | Priority | Effort | Status | Dependencies |
|--------|-------|----------|--------|--------|--------------|
| TT-001 | Unify identity model | P2 | Large | Open | None |
| TT-002 | Restrict Envoy mesh visibility | P1 | Medium | Open | None |
| TT-003 | Secure JWT distribution | P0 | Large | Open | TT-001 |
| TT-004 | Harden VM image | P2 | Medium | Open | None |
| TT-005 | Isolate session data | P1 | Medium | Open | TT-001 |
| TT-006 | Enable internal TLS | P1 | Large | Open | TT-002 |
| TT-007 | Restrict egress scope | P0 | Small | Open | TT-003 |
| TT-008 | Remove PII from tokens | P1 | Small | Open | TT-003 |
| TT-009 | Strip kernel metadata | P3 | Small | Open | None |
| TT-010 | Mount /proc with hidepid | P1 | Small | Open | TT-001 |

---

## TT-001: Unify Identity Model
**Source:** CCR-2026-001  
**Priority:** P2  
**Effort:** Large  
**Assignee:** CCR Platform Team  

### Problem
Three users (root, claude, ubuntu) with conflicting ownership. Root filesystem owned by claude:ubuntu but all processes run as root. The claude user exists but runs nothing and is locked out of critical paths.

### Validation (confirmed 2026-04-05)
```
/ owned by claude:ubuntu — CONFIRMED
All processes run as root — CONFIRMED
claude groups: claude only — CONFIRMED
ubuntu has sudo group — CONFIRMED
```

### Remediation Steps
1. **Decide on execution identity:** Either run claude process as `claude` user OR remove the `claude`/`ubuntu` users entirely
2. If running as `claude`:
   - Add claude to required groups: `usermod -aG root,redis,ubuntu,docker claude`
   - Fix squashfs mount permissions: `chmod 755 /opt/claude-code/ /opt/env-runner/`
   - Grant claude access to session data: `chown -R claude:claude /root/.claude/`
   - Move session data to `/home/claude/.claude/`
   - Fix session token access: `chown claude:claude /run/ccr/session_token`
3. If removing users:
   - `userdel claude && userdel ubuntu`
   - `chown root:root /`
4. Remove `sudo` group membership from `ubuntu` if user is retained
5. Remove unnecessary SUID binaries:
   ```bash
   chmod u-s /usr/bin/newgrp /usr/bin/chfn /usr/bin/chsh /usr/bin/gpasswd
   ```

### Acceptance Criteria
- Single coherent identity model (one user runs, one user owns)
- No SUID binaries beyond mount/umount/su
- `eden-access identity` shows no conflicts

---

## TT-002: Restrict Envoy Mesh Visibility
**Source:** CCR-2026-002  
**Priority:** P1  
**Effort:** Medium  
**Assignee:** CCR Network Team  

### Problem
Every IP in 21.0.0.0/24+ responds on port 15004, allowing full mesh enumeration from inside any VM.

### Validation (confirmed 2026-04-05)
```
21.0.0.1:15004 OPEN — CONFIRMED
21.0.0.128:15004 OPEN — CONFIRMED
21.0.0.255:15004 OPEN — CONFIRMED
```

### Remediation Steps
1. Add iptables rules to Firecracker network config limiting outbound connections to assigned proxy IP only:
   ```bash
   iptables -A OUTPUT -d 21.0.0.75 -p tcp --dport 15004 -j ACCEPT
   iptables -A OUTPUT -d 21.0.0.0/8 -j DROP
   ```
2. Alternatively, configure the virtio-net device with MAC-based filtering at the Firecracker VMM level
3. Assign each VM a specific proxy endpoint rather than allowing any mesh node
4. Move control plane ports (2024, 2025) from `0.0.0.0` to `127.0.0.1` or vsock

### Acceptance Criteria
- VM can only reach its assigned proxy IP
- Port scan of 21.0.0.0/24 returns no results except assigned IP
- Control plane ports not reachable from gateway network

---

## TT-003: Secure JWT Distribution
**Source:** CCR-2026-003  
**Priority:** P0 (Critical)  
**Effort:** Large  
**Assignee:** CCR Auth Team  

### Problem
Egress JWT embedded in cleartext across 11+ environment variables. Any process in VM can read tokens. Container binding disabled. Wildcard host access.

### Validation (confirmed 2026-04-05)
```
Session JWT: 701 bytes at /run/ccr/session_token — CONFIRMED
Egress JWT in 11 env vars — CONFIRMED
allowed_hosts: * — CONFIRMED
enforce_container_binding: false — CONFIRMED
```

### Remediation Steps
1. **Remove JWT from environment variables.** Replace HTTP_PROXY credential embedding with:
   - Unix domain socket proxy (preferred)
   - Sidecar proxy process that injects auth headers transparently
   - File descriptor passing (like FD 3/4 pattern already used for OAuth)
2. **Enable container binding:** Set `enforce_container_binding: "true"` in egress JWT claims
3. **Restrict allowed_hosts:** Replace `"*"` with allowlist:
   ```json
   "allowed_hosts": "github.com,*.github.com,registry.npmjs.org,pypi.org,crates.io,api.anthropic.com"
   ```
4. **Reduce TTL:** Change from 4 hours to 30-60 minutes with automatic refresh
5. **Suppress JAVA_TOOL_OPTIONS:** Use `-XX:-PrintVMOptions` or proxy config file instead

### Acceptance Criteria
- `env | grep jwt` returns nothing
- Egress limited to allowlisted hosts
- Container binding enforced
- JWT TTL < 60 minutes

---

## TT-004: Harden VM Image
**Source:** CCR-2026-004  
**Priority:** P2  
**Effort:** Medium  
**Assignee:** CCR Platform Team  

### Problem
VM image contains dormant services (Redis, PostgreSQL, Docker), extensive unnecessary toolchains, and kernel build metadata exposing internal infrastructure.

### Validation (confirmed 2026-04-05)
```
Dormant services: docker, postgresql, redis-server — CONFIRMED
16 toolchains in /opt/ — CONFIRMED
Build host exposed: argocd@coder-xiangbin-xb-home-2-0 — CONFIRMED
```

### Remediation Steps
1. **Remove dormant services from base image:**
   ```bash
   apt-get purge redis-server postgresql docker.io dbus
   rm -rf /etc/redis /var/lib/redis /var/lib/postgresql
   ```
2. **Dynamic toolchain provisioning:** Instead of including all toolchains in base image:
   - Detect required toolchains from repository config (package.json, Cargo.toml, Gemfile, pom.xml)
   - Mount only required toolchains as additional squashfs volumes
3. **Sanitize kernel build string:**
   - Set `CONFIG_LOCALVERSION=""` or use a generic hostname for kernel builds
   - Or: mask /proc/version in the init process
4. **Remove container_info.json** or move it to a restricted path
5. **Clean pivot_root remnant:** `rmdir /old_root`

### Acceptance Criteria
- `ls /etc/init.d/` shows no dormant services
- Toolchains match repository requirements only
- `/proc/version` contains no internal hostnames
- `/container_info.json` does not exist

---

## TT-005: Isolate Session Data
**Source:** CCR-2026-005  
**Priority:** P1  
**Effort:** Medium  
**Assignee:** CCR Platform Team  

### Problem
Current session can read all prior session conversation histories. 14 session files totaling 9.3MB accessible. No disk encryption. Unrestricted /proc access.

### Validation (confirmed 2026-04-05)
```
Session files: 14 — CONFIRMED (increased from 8)
Total data: 9.3MB — CONFIRMED (increased from 3.4MB)
/proc unrestricted — CONFIRMED
No disk encryption — CONFIRMED
SSH dirs exist — CONFIRMED
```

### Remediation Steps
1. **Session isolation:** On session start, remove or encrypt prior session JSONL files:
   ```bash
   # Option A: Delete prior sessions
   find /root/.claude/projects/ -name '*.jsonl' -not -name '<current-session>.jsonl' -delete
   
   # Option B: Encrypt with session-derived key
   for f in /root/.claude/projects/*/*.jsonl; do
     openssl enc -aes-256-gcm -in "$f" -out "$f.enc" -k "$SESSION_KEY"
     rm "$f"
   done
   ```
2. **Mount /proc with hidepid:**
   ```bash
   mount -o remount,hidepid=2 /proc
   ```
3. **Ephemeral storage for sensitive data:**
   ```bash
   mount -t tmpfs -o size=512M,mode=700 tmpfs /root/.claude/sessions/
   mount -t tmpfs -o size=2G,mode=700 tmpfs /root/.claude/projects/
   ```
4. **Remove SSH directories:** `rm -rf /root/.ssh /home/claude/.ssh`
5. **Minimize shell snapshots:** Cap snapshot size or exclude environment variables containing tokens

### Acceptance Criteria
- Session can only read its own conversation data
- `cat /proc/1/environ` fails for non-root processes (if privilege separation implemented)
- Sensitive data on tmpfs, not persistent ext4
- No SSH directories present

---

## TT-006: Enable Internal TLS
**Source:** CCR-2026-002  
**Priority:** P1  
**Effort:** Large  
**Assignee:** CCR Network Team  
**Depends:** TT-002  

### Problem
Traffic between VM and Envoy proxy is plaintext HTTP. JWT tokens transmitted unencrypted on internal network segment.

### Remediation Steps
1. Configure Envoy listeners on 15004 to require TLS (mTLS preferred)
2. Provision per-VM client certificates via Firecracker metadata or vsock
3. Pin Envoy's CA certificate in the VM image
4. Update HTTP_PROXY to use `https://` scheme
5. Verify TLS with: `openssl s_client -connect 21.0.0.75:15004`

### Acceptance Criteria
- Plaintext HTTP to 21.0.0.x:15004 refused
- All proxy traffic encrypted
- Certificate pinned in VM

---

## TT-007: Restrict Egress Scope
**Source:** CCR-2026-003  
**Priority:** P0 (Critical)  
**Effort:** Small  
**Assignee:** CCR Auth Team  
**Depends:** TT-003  

### Problem
`allowed_hosts: "*"` permits connections to any internet host.

### Remediation Steps
1. Generate per-session egress JWT with host allowlist based on repository dependencies
2. Default allowlist:
   ```
   github.com, *.github.com
   registry.npmjs.org
   pypi.org, files.pythonhosted.org
   crates.io, static.crates.io
   rubygems.org
   repo1.maven.org
   api.anthropic.com
   ```
3. Allow user to request additional hosts via session configuration
4. Envoy enforces allowlist server-side regardless of JWT claim

### Acceptance Criteria
- `curl https://httpbin.org/ip` through proxy fails
- `curl https://github.com` through proxy succeeds
- JWT `allowed_hosts` contains explicit list, not `"*"`

---

## TT-008: Remove PII from Tokens
**Source:** CCR-2026-003  
**Priority:** P1  
**Effort:** Small  
**Assignee:** CCR Auth Team  
**Depends:** TT-003  

### Problem
`account_email` in session JWT payload. Base64 decoded by any process.

### Remediation Steps
1. Remove `account_email` claim from session ingress JWT
2. Replace with opaque `account_id` (hash or UUID only)
3. If email needed for audit trail, keep it server-side only
4. Audit all JWT issuers for unnecessary PII claims

### Acceptance Criteria
- Decoded JWT payload contains no email addresses
- No human-readable PII in any token accessible to the VM

---

## TT-009: Strip Kernel Metadata
**Source:** CCR-2026-004  
**Priority:** P3  
**Effort:** Small  
**Assignee:** CCR Platform Team  

### Problem
`/proc/version` exposes build host `argocd@coder-xiangbin-xb-home-2-0`.

### Remediation Steps
1. Set `CONFIG_LOCALVERSION="-ccr"` in kernel config
2. Build kernel in CI with sanitized hostname:
   ```bash
   hostname "ccr-builder" && make -j$(nproc)
   ```
3. Or mask at runtime: `echo "Linux ccr-vm" > /proc/sys/kernel/version` (if writable)

### Acceptance Criteria
- `/proc/version` contains no internal hostnames or developer identifiers

---

## TT-010: Mount /proc with hidepid
**Source:** CCR-2026-005  
**Priority:** P1  
**Effort:** Small  
**Assignee:** CCR Platform Team  
**Depends:** TT-001 (requires privilege separation first)  

### Problem
Any process can read any other process's environment via `/proc/<pid>/environ`.

### Remediation Steps
1. Remount /proc in init:
   ```bash
   mount -o remount,hidepid=2,gid=0 /proc
   ```
2. Only root (or a dedicated monitoring group) can see other processes
3. Test that claude process can still access its own /proc/self/*

### Acceptance Criteria
- Non-root process cannot read `/proc/1/environ`
- Claude process can still read `/proc/self/statm` (for memory monitoring)

---

## Implementation Order

### Phase 1: Critical (Week 1)
1. **TT-007** — Restrict egress scope (small change, highest impact)
2. **TT-003** — Secure JWT distribution (remove from env vars)

### Phase 2: High Priority (Week 2-3)
3. **TT-002** — Restrict mesh visibility (iptables/VMM rules)
4. **TT-005** — Isolate session data (tmpfs + cleanup)
5. **TT-008** — Remove PII from tokens
6. **TT-010** — Mount /proc with hidepid

### Phase 3: Medium Priority (Week 4-6)
7. **TT-001** — Unify identity model (largest architectural change)
8. **TT-006** — Enable internal TLS
9. **TT-004** — Harden VM image

### Phase 4: Low Priority (Backlog)
10. **TT-009** — Strip kernel metadata

---

## Validation Checklist

After all patches applied, run full validation:

```bash
# Build and run auditor
cd /home/user/Eden/tools/eden-access
cargo build --release
./target/release/eden-access audit
./target/release/eden-access identity
./target/release/eden-access network

# Manual checks
env | grep -i jwt           # Should return nothing
stat -c '%U:%G' /           # Should be root:root
id claude                   # Should have required groups OR not exist
ls /etc/init.d/             # No dormant services
cat /proc/version           # No internal hostnames
ls /root/.claude/projects/*/*.jsonl | wc -l  # Should be 1 (current only)
curl http://21.0.0.1:15004  # Should timeout/refuse (mesh restricted)
```

---

**Document Control:** This runbook should be updated as tickets are resolved. Each ticket resolution should include the commit hash of the fix and the date validated.
