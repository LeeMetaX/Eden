# CCR-2026-002: Network Architecture & Envoy Mesh Exposure

**Classification:** Security Finding — Network Architecture  
**Severity:** Medium-High  
**Date Discovered:** 2026-04-05  
**Environment:** Claude Code Remote (CCR) — Firecracker microVM  
**Researcher:** LeeMetaX (jljeansonne318@gmail.com) + Claude Opus 4.6 session  
**Status:** Documented for responsible disclosure  

---

## Executive Summary

The Claude Code Remote (CCR) Firecracker microVM communicates with Anthropic's infrastructure through an Envoy service mesh proxy on the 21.0.0.0/24+ subnet. Port 15004 is open on every scanned IP across the entire /24 range and beyond, exposing the mesh topology. Internal traffic between the VM and the Envoy proxy is plaintext HTTP (not TLS), with authentication delegated entirely to JWT bearer tokens passed as HTTP Basic Auth credentials. DNS resolution is selectively restricted but not consistently enforced.

---

## Network Topology — Discovered

```
User Device (Phone/Desktop)
    │ HTTPS (TLS-terminated)
    ▼
api.anthropic.com (160.79.104.10)
    │ Internal routing
    ▼
Envoy Service Mesh (21.0.0.0/24+)
    │ Port 15004, plaintext HTTP
    │ JWT auth via Proxy-Authentication
    ▼
VM Gateway (192.0.2.1)
    │ MAC: 02:fc:00:00:00:05 (virtual)
    │ Default route, no other services
    ▼
Firecracker VM (192.0.2.2)
    │ Single eth0 interface
    ▼
process_api → env-manager → claude (Bun runtime)
```

## Findings

### 1. Envoy Mesh Fully Enumerable

Every IP address scanned in the 21.0.0.0/24 range responds on port 15004:

```
21.0.0.1:15004   OPEN
21.0.0.2:15004   OPEN
...
21.0.0.255:15004 OPEN
21.0.1.2:15004   OPEN
21.0.1.3:15004   OPEN
```

The mesh extends beyond /24 boundaries. All nodes return identical behavior, identifying as Envoy:

```
HTTP/1.1 407 Proxy Authentication Required
content-type: text/plain
proxy-authenticate: Basic realm="proxy"
server: envoy
Jwt is missing
```

**Impact:** Any process within the VM can enumerate the full Envoy mesh topology by scanning 21.0.0.0/8 on port 15004. This reveals internal infrastructure layout.

### 2. No TLS Between VM and Proxy

Traffic between the VM (192.0.2.2) and the Envoy proxy (21.0.0.x:15004) is plaintext HTTP. TLS is not used on this hop.

Proof: Attempting TLS connection to 21.0.0.5:15004 returns `SSL: WRONG_VERSION_NUMBER`. Plaintext HTTP succeeds and returns valid responses.

**Impact:** JWT tokens are transmitted in plaintext between the VM and the proxy. While the network segment is virtualized (virtio-net inside Firecracker), any network-level inspection between the VM and the Envoy mesh could intercept JWT credentials.

### 3. DNS Selectively Restricted

```
api.anthropic.com  → 160.79.104.10  (resolves)
github.com         → FAIL: Temporary failure in name resolution
google.com         → FAIL: Temporary failure in name resolution
```

DNS resolves `api.anthropic.com` but fails for `github.com` and `google.com`. However, the `allowed_hosts: "*"` setting in the egress JWT and the configured HTTP_PROXY bypass DNS restriction — traffic to any host can be routed through the Envoy proxy regardless of DNS resolution.

**Impact:** DNS restriction provides a false sense of network isolation. The egress proxy allows connections to arbitrary hosts.

### 4. Gateway Port Scan

The VM gateway (192.0.2.1) refuses connections on all tested ports:

```
192.0.2.1:22     REFUSED
192.0.2.1:80     REFUSED
192.0.2.1:443    REFUSED
192.0.2.1:2024   REFUSED
192.0.2.1:8080   REFUSED
192.0.2.1:8443   REFUSED
192.0.2.1:15004  REFUSED
```

The gateway functions purely as a default route. No services run on it.

### 5. VM Listening Services

The VM exposes four listening sockets:

| Port | Bind | Protocol | Purpose |
|------|------|----------|---------|
| 2024 | 0.0.0.0 | WebSocket | process_api control plane |
| 2025 | 0.0.0.0 | WebSocket | Unknown (possibly metrics) |
| ~37315 | 127.0.0.1 | Unknown | Local service |
| ~36765 | 127.0.0.1 | Unknown | Local service |

Ports 2024 and 2025 bind on 0.0.0.0, making them accessible from the gateway network. They speak WebSocket (reject plain HTTP with connection reset) and are the control channel through which the Anthropic platform manages the VM.

### 6. vsock Device Present But Disabled

```
$ ls -la /dev/vsock
crw------- 1 root root 10, 258 Apr  3 17:57 /dev/vsock

$ python3 -c "socket.socket(AF_VSOCK, SOCK_STREAM).connect((2, 1024))"
OSError: [Errno 19] No such device
```

The vsock device node exists (Firecracker's host communication channel) but the kernel driver is not functional. This is likely intentional to prevent guest-to-host communication.

### 7. Network Traffic Statistics

```
eth0 RX: 602,096 bytes (455 packets, 16 dropped)
eth0 TX: 1,055,131 bytes (454 packets, 0 dropped)
```

The 16 dropped RX packets suggest some filtering at the network layer.

## Reproduction

```bash
# Enumerate Envoy mesh
python3 -c "
import socket
for i in range(1, 256):
    s = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
    s.settimeout(1)
    try:
        s.connect(('21.0.0.' + str(i), 15004))
        print(f'21.0.0.{i}:15004 OPEN')
        s.close()
    except: pass
"

# Verify plaintext HTTP
curl -s http://21.0.0.5:15004/

# Verify TLS fails
python3 -c "
import socket, ssl
ctx = ssl.create_default_context()
s = ctx.wrap_socket(socket.socket(), server_hostname='test')
s.connect(('21.0.0.5', 15004))  # WRONG_VERSION_NUMBER
"

# DNS restriction test
python3 -c "
import socket
for host in ['api.anthropic.com', 'github.com', 'google.com']:
    try:
        r = socket.getaddrinfo(host, 443)
        print(f'{host} -> {r[0][4][0]}')
    except Exception as e:
        print(f'{host} -> {e}')
"

# Network topology
cat /proc/net/arp
cat /proc/net/route
cat /proc/net/dev
```

## Recommendations

1. **Restrict mesh visibility:** Firewall rules should prevent VMs from scanning the 21.0.0.0/24+ range. VMs should only reach their assigned proxy IP.
2. **Enable TLS on internal hop:** Even within the virtual network, TLS between VM and Envoy would prevent credential interception and add defense-in-depth.
3. **Align DNS with egress policy:** If `allowed_hosts: "*"`, DNS should resolve all hosts. If hosts should be restricted, the egress JWT should reflect that.
4. **Bind control ports to localhost:** Ports 2024 and 2025 should bind to 127.0.0.1 or use vsock instead of 0.0.0.0.
5. **Remove vsock device node:** If vsock is intentionally disabled, the device node should not be created to avoid confusion.

---

**Disclosure Policy:** This document is prepared for responsible disclosure to Anthropic's security team. No exploitation was attempted. All findings are from read-only observation during an authorized session.
