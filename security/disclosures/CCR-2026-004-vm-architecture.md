# CCR-2026-004: Firecracker VM Architecture & Attack Surface

**Classification:** Security Finding — Infrastructure Architecture  
**Severity:** Medium  
**Date Discovered:** 2026-04-05  
**Environment:** Claude Code Remote (CCR) — Firecracker microVM  
**Researcher:** LeeMetaX (jljeansonne318@gmail.com) + Claude Opus 4.6 session  
**Status:** Documented for responsible disclosure  

---

## Executive Summary

The Claude Code Remote platform runs inside a Firecracker microVM with a custom Linux 6.18.5 kernel, a single Rust binary as PID 1, and a minimal but heavily-provisioned userspace. While the VM provides strong hardware-level isolation, the internal configuration contains a broad attack surface: full root access, extensive development toolchains, dormant service infrastructure (Redis, PostgreSQL, Docker), 13 SUID binaries, and kernel build metadata that exposes internal CI/CD hostnames. The VM is designed as an ephemeral single-purpose appliance but is provisioned as a full development workstation.

---

## VM Specification

| Property | Value |
|----------|-------|
| Hypervisor | Firecracker (Rust) |
| Kernel | Linux 6.18.5, custom compiled |
| Kernel build host | `argocd@coder-xiangbin-xb-home-2-0` |
| Kernel build date | Wed Jan 14 17:56:08 UTC 2026 |
| Kernel build compiler | gcc (Ubuntu 11.4.0-1ubuntu1~22.04.2) 11.4.0 |
| CPU | 4x Intel Xeon @ 2.10GHz |
| RAM | 16GB (no swap) |
| Root filesystem | ext4 on /dev/vda (252GB) |
| Read-only mounts | squashfs: /dev/vdb (claude-code, 61MB), /dev/vdc (env-runner, 17MB) |
| Network | Single virtio-net eth0, 192.0.2.2/24 |
| Kernel modules | Disabled (boot param: `nomodule`) |
| Memory zeroing | Enabled (boot param: `init_on_free=1`) |
| IPv6 | Disabled |
| cgroups | cpu, cpuacct, memory, devices, freezer, blkio, pids |

## Findings

### 1. Kernel Build Metadata Exposure

```
$ cat /proc/version
Linux version 6.18.5 (argocd@coder-xiangbin-xb-home-2-0) 
(gcc (Ubuntu 11.4.0-1ubuntu1~22.04.2) 11.4.0, 
GNU ld (GNU Binutils for Ubuntu) 2.38) 
#2 SMP PREEMPT_DYNAMIC Wed Jan 14 17:56:08 UTC 2026
```

**Exposed information:**
- Build system uses ArgoCD (GitOps deployment tool)
- Build hostname: `coder-xiangbin-xb-home-2-0` (identifies internal developer workstation or CI runner)
- Compiler version: gcc 11.4.0 on Ubuntu 22.04
- Kernel is build #2 (recently compiled, few iterations)

**Impact:** Provides intelligence about internal build infrastructure, tooling choices, and developer environments.

### 2. Dormant Service Infrastructure

The VM image contains fully installed but not running services:

```
/etc/init.d/redis-server    → Redis (installed, not running)
/etc/init.d/postgresql      → PostgreSQL 16 (installed, not running)
/etc/init.d/docker          → Docker (installed, not running)
/etc/init.d/dbus            → D-Bus (installed, not running)
```

Supporting evidence:
- `/etc/redis/redis.conf` — 106KB full configuration
- `/var/lib/postgresql/` — PostgreSQL data directory exists
- `/run/postgresql/` — Socket directory exists
- Docker group (gid 996) exists with no members

**Impact:** These services could be started by any process running as root. Redis and PostgreSQL could be used for data exfiltration or as C2 infrastructure if the network allowed it.

### 3. Extensive Development Toolchains

The VM contains far more tooling than required for a code editing session:

| Toolchain | Versions | Location |
|-----------|----------|----------|
| Node.js | 20, 21, 22 | /opt/node20, node21, node22 |
| Ruby | 3.1.6, 3.2.6, 3.3.6 | /opt/ruby-3.x, /opt/rbenv |
| Rust | 1.94.1 (stable) | /root/.rustup, /root/.cargo |
| Java | Maven 3.9.11, Gradle 8.14.3 | /opt/maven, /opt/gradle |
| Python | 3.11 | System |
| Playwright | Browsers included | /opt/pw-browsers |
| NVM | Present | /opt/nvm |
| Bun | Runtime for Claude process | /root/.bun |

**Impact:** Each toolchain expands the attack surface. Compiler toolchains (Rust, gcc) enable building arbitrary binaries. Playwright includes browser engines that could render external content.

### 4. Process Architecture

```
PID 1: /process_api (Rust/Tokio, 7 threads)
  └─ PID 515: /bin/sh (init script)
       └─ PID 519: environment-manager (10 threads)
            └─ PID 533: claude/Bun (14 threads)
                 ├─ 3x HeapHelper (GC)
                 ├─ 4x Bun Pool (JS workers)
                 ├─ 1x HTTP Client
                 ├─ 1x File Watcher (inotify)
                 └─ 3x JITWorker (compilation)
```

All processes run as root (uid 0). There is no privilege separation between the control plane (process_api), the session manager (environment-manager), and the user-facing process (claude).

### 5. pivot_root Remnant

```
$ ls -la /old_root/
total 8
drwxr-xr-x  2 root   root   4096 Apr  4 05:52 .
drwxr-xr-x 21 claude ubuntu 4096 Apr  5 04:15 ..
```

An empty `/old_root/` directory indicates that `pivot_root` was used during boot — the VM's initial rootfs was replaced with the ext4 filesystem. This is standard Firecracker practice but the empty directory confirms the boot sequence.

### 6. Container Identity

```json
// /container_info.json
{
  "container_name": "container_016TbofMQJR2rq5TNWBYp2WR--claude_code_remote--683944"
}
```

The container naming convention reveals:
- Container ID prefix: `016TbofMQJR2rq5TNWBYp2WR`
- Service type: `claude_code_remote`
- Instance suffix: `683944`

### 7. Security Hardening Present

Positive security measures observed:
- `nomodule` — prevents kernel module loading
- `init_on_free=1` — zeros freed memory pages (prevents data leaks)
- `ipv6.disable=1` — reduces network attack surface
- Squashfs mounts — immutable code, cannot be modified at runtime
- No kernel modules file (`/proc/modules` does not exist)
- cgroup limits configured (memory, CPU, PIDs)
- `panic=1` — reboot on kernel panic (prevents hanging in exploitable state)

### 8. Interrupt Map Reveals Hardware

```
virtio0 — /dev/vda (root filesystem)
virtio1 — /dev/vdb (claude-code squashfs)
virtio2 — /dev/vdc (env-runner squashfs)
virtio3 — network (virtio4-input/output on separate IRQs)
virtio4 — network config
ttyS0   — serial console
ACPI:Ged — power management
PTP0    — precision time protocol
```

## Reproduction

```bash
# Kernel build metadata
cat /proc/version
uname -a

# Service inventory
ls /etc/init.d/
cat /etc/redis/redis.conf | head -5

# Toolchain inventory
ls /opt/
/root/.cargo/bin/rustc --version
ls /opt/node*/bin/

# Process tree
ps -eLfww | grep -v '\[' | head -20

# Container identity
cat /container_info.json

# Boot parameters
cat /proc/cmdline

# Interrupt map
cat /proc/interrupts

# Block devices
lsblk 2>/dev/null || cat /proc/partitions

# cgroup configuration
mount | grep cgroup
```

## Recommendations

1. **Strip kernel version string:** Remove build hostname and user from `/proc/version` using `CONFIG_LOCALVERSION` or by sanitizing the build environment
2. **Remove dormant services:** Redis, PostgreSQL, Docker, and D-Bus are unnecessary in an ephemeral code editing VM. Remove their packages entirely.
3. **Reduce toolchain surface:** Provision only the toolchains required for the specific repository being worked on, not all supported languages
4. **Implement privilege separation:** Run the claude process as the `claude` user (uid 999) instead of root
5. **Remove container identity file:** `/container_info.json` exposes infrastructure naming conventions
6. **Clean pivot_root remnant:** Remove `/old_root/` directory

---

**Disclosure Policy:** This document is prepared for responsible disclosure to Anthropic's security team. No exploitation was attempted. All findings are from read-only observation during an authorized session.
