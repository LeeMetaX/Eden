# CCR-2026-003: Dual JWT Authentication & Egress Control Exposure

**Classification:** Security Finding — Authentication & Authorization  
**Severity:** High  
**Date Discovered:** 2026-04-05  
**Environment:** Claude Code Remote (CCR) — Firecracker microVM  
**Researcher:** LeeMetaX (jljeansonne318@gmail.com) + Claude Opus 4.6 session  
**Status:** Documented for responsible disclosure  

---

## Executive Summary

The Claude Code Remote environment uses two distinct JWT tokens for authentication: a session ingress token and an egress control token. Both tokens are accessible to any process running in the VM. The egress token is embedded in cleartext across 10+ environment variables, grants wildcard host access (`allowed_hosts: "*"`), has container binding disabled (`enforce_container_binding: "false"`), and contains personally identifiable information (account email). Any code executed within the VM — including user-installed packages, build scripts, or CI pipelines — can read these tokens and make authenticated requests to external services through the Anthropic proxy.

---

## Token Inventory

### Token 1: Session Ingress JWT

**Location:** `/run/ccr/session_token` (file, 600 permissions)

**Header:**
```json
{
  "typ": "JWT",
  "alg": "ES256",
  "kid": "<key-id>"
}
```

**Payload:**
```json
{
  "iss": "session-ingress",
  "aud": ["anthropic-api"],
  "session_id": "cse_<session-id>",
  "organization_uuid": "<org-uuid>",
  "iat": <timestamp>,
  "exp": <timestamp>,
  "account_uuid": "<account-uuid>",
  "account_email": "<user-email>",
  "application": "ccr",
  "role": "worker",
  "sources": ["<org>/<repo>"]
}
```

**Properties:**
- Algorithm: ES256 (ECDSA P-256)
- TTL: 4 hours
- Scope: Session-specific, repo-specific
- File permissions: 600 (root only)
- Contains: account email, org UUID, account UUID

### Token 2: Egress Control JWT

**Location:** Environment variables (10+ copies in cleartext)

**Payload:**
```json
{
  "iss": "anthropic-egress-control",
  "organization_uuid": "<org-uuid>",
  "iat": <timestamp>,
  "exp": <timestamp>,
  "allowed_hosts": "*",
  "is_hipaa_regulated": "false",
  "is_ant_hipi": "false",
  "use_egress_gateway": "true",
  "enforce_centralized_egress": "false",
  "session_id": "cse_<session-id>",
  "container_id": "container_<id>--claude_code_remote--<hash>",
  "enforce_container_binding": "false"
}
```

**Properties:**
- Algorithm: ES256
- TTL: 4 hours
- Scope: Wildcard (`allowed_hosts: "*"`)
- Container binding: NOT enforced
- Present in: HTTP_PROXY, HTTPS_PROXY, http_proxy, https_proxy, npm_config_proxy, npm_config_https_proxy, YARN_HTTP_PROXY, YARN_HTTPS_PROXY, GLOBAL_AGENT_HTTP_PROXY, GLOBAL_AGENT_HTTPS_PROXY, JAVA_TOOL_OPTIONS

### Token 3: MCP CodeSign Token

**Location:** `CODESIGN_MCP_TOKEN` environment variable

**Format:** Base64-encoded token (not JWT)
**Purpose:** Authentication for MCP GitHub tools

### Token 4-5: File Descriptor Tokens

**Location:** 
- File descriptor 3 (`CLAUDE_CODE_WEBSOCKET_AUTH_FILE_DESCRIPTOR`)
- File descriptor 4 (`CLAUDE_CODE_OAUTH_TOKEN_FILE_DESCRIPTOR`)

**Purpose:** WebSocket control plane auth and OAuth token for API access

## Findings

### 1. Egress JWT in Cleartext Across Environment

The egress JWT is embedded as the password component of proxy URLs in 10+ environment variables:

```
HTTP_PROXY=http://<container_id>:jwt_<full-token>@21.0.0.75:15004
```

Any process in the VM can read these via:
```bash
env | grep PROXY
cat /proc/self/environ
cat /proc/533/environ  # Claude process
```

**Impact:** Any code executed in the VM — npm packages, pip packages, build scripts, test suites, pre-commit hooks — can harvest the egress JWT.

### 2. Wildcard Host Access

```json
"allowed_hosts": "*"
```

The egress JWT permits connections to any host on the internet. Combined with the proxy configuration, any process can make authenticated outbound requests to arbitrary destinations.

### 3. Container Binding Disabled

```json
"enforce_container_binding": "false"
```

The JWT is not cryptographically bound to this specific container. If exfiltrated, it could potentially be used from another container or external system within the token's TTL.

### 4. PII in Token Payloads

Both JWTs contain:
- `organization_uuid` — identifies the Anthropic organization
- `session_id` — identifies this specific session
- `container_id` — identifies this VM instance

The session ingress JWT additionally contains:
- `account_uuid` — identifies the user account
- `account_email` — the user's email address in plaintext

JWT payloads are base64-encoded (not encrypted). Any process can decode them.

### 5. Infrastructure Metadata in no_proxy

The `no_proxy`/`NO_PROXY` environment variables reveal internal infrastructure:

```
169.254.169.254          — Cloud metadata service (AWS/GCP instance metadata)
metadata.google.internal — GCP-specific metadata endpoint  
*.svc.cluster.local      — Kubernetes internal services
*.googleapis.com         — Google Cloud APIs
*.google.com             — Google services
```

This confirms the platform runs on Google Cloud Platform with Kubernetes orchestration.

### 6. JAVA_TOOL_OPTIONS Exposes Full Credentials

The `JAVA_TOOL_OPTIONS` environment variable contains the proxy credentials in a format that Java logs on startup:

```
-Dhttp.proxyPassword=jwt_<full-token>
-Dhttps.proxyPassword=jwt_<full-token>
```

Java prints `JAVA_TOOL_OPTIONS` to stderr when a JVM starts, potentially logging the JWT to build output or CI logs.

## Attack Scenarios

### Scenario A: Supply Chain Token Harvest
1. Malicious npm/pip package is installed as a dependency
2. Package reads `HTTP_PROXY` environment variable during install
3. JWT is extracted and exfiltrated through the proxy itself
4. Attacker uses JWT to make authenticated requests for 4 hours

### Scenario B: Build Log Exposure
1. Java build tool runs (Maven, Gradle)
2. JVM prints `JAVA_TOOL_OPTIONS` to stderr (standard JVM behavior)
3. Build logs containing JWT are stored in CI system
4. JWT accessible to anyone with CI log access

### Scenario C: Process Memory Inspection
1. Any process reads `/proc/<pid>/environ` for any other process
2. All environment variables (including JWTs) are accessible
3. No privilege escalation needed — all processes run as root

## Reproduction

```bash
# Read egress JWT from environment
echo $HTTP_PROXY | sed 's/.*jwt_\(.*\)@.*/\1/' | cut -d. -f2 | base64 -d 2>/dev/null

# Read session JWT from file
cat /run/ccr/session_token

# Read tokens from any process's environment
cat /proc/533/environ | tr '\0' '\n' | grep PROXY

# Decode JWT payload (no verification needed — base64 only)
python3 -c "
import base64, json
token = '<base64-payload>'
token += '=' * (4 - len(token) % 4)
print(json.dumps(json.loads(base64.urlsafe_b64decode(token)), indent=2))
"

# Verify wildcard egress
curl -x $HTTP_PROXY https://httpbin.org/ip 2>&1
```

## Recommendations

1. **Restrict `allowed_hosts`:** Replace `"*"` with an allowlist of required hosts (GitHub, package registries, API endpoints)
2. **Enable container binding:** Set `enforce_container_binding: "true"` to prevent token reuse outside the originating container
3. **Remove PII from JWTs:** Account email should not be in the token payload. Use opaque identifiers only.
4. **Isolate proxy credentials:** Use a Unix domain socket or file descriptor (like tokens 4-5) instead of embedding JWTs in environment variables
5. **Suppress JAVA_TOOL_OPTIONS logging:** Use `-XX:-PrintVMOptions` or move proxy config to a file
6. **Restrict /proc access:** Mount /proc with `hidepid=2` to prevent cross-process environment reading
7. **Reduce TTL:** 4-hour TTL is long for an ephemeral session. Consider 30-60 minutes with automatic refresh.
8. **Encrypt JWT payloads:** Use JWE (JSON Web Encryption) instead of JWS to prevent payload inspection

---

**Disclosure Policy:** This document is prepared for responsible disclosure to Anthropic's security team. No exploitation was attempted. All findings are from read-only observation during an authorized session.
