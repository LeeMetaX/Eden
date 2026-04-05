# CCR-2026-001: Fractured Identity Model in Claude Code Remote VM

**Classification:** Security Finding — Privilege/Access Model  
**Severity:** Medium  
**Date Discovered:** 2026-04-05  
**Environment:** Claude Code Remote (CCR) — Firecracker microVM  
**Researcher:** LeeMetaX (jljeansonne318@gmail.com) + Claude Opus 4.6 session  
**Status:** Documented for responsible disclosure  

---

## Executive Summary

The Claude Code Remote (CCR) Firecracker microVM contains a fractured identity model with three distinct user principals (root, claude, ubuntu) whose ownership boundaries conflict with process execution boundaries. The `claude` user (uid 999) owns the root filesystem `/` but runs no processes, while `root` (uid 0) runs all processes but does not own the filesystem. This creates an incoherent access model with potential for privilege confusion attacks.

---

## Environment

- **Platform:** Firecracker microVM (Rust hypervisor)
- **Kernel:** Linux 6.18.5 (custom compiled, Jan 14 2026)
- **Init:** `/process_api` (Rust/Tokio binary, PID 1)
- **Boot params:** `console=ttyS0 reboot=k panic=1 nomodule rdinit=/process_api init_on_free=1`
- **CPU:** 4x Intel Xeon @ 2.10GHz
- **RAM:** 16GB, no swap
- **Root FS:** ext4 on /dev/vda (252GB)
- **Read-only mounts:** squashfs on /dev/vdb (/opt/claude-code), /dev/vdc (/opt/env-runner)

## Findings

### 1. Root Filesystem Ownership

```
$ stat /
Access: (0755/drwxr-xr-x)  Uid: (999/claude)  Gid: (1000/ubuntu)
```

The root filesystem `/` is owned by `claude:ubuntu`, but all userspace processes execute as `root` (uid 0). This means:
- The filesystem owner has no running process to exercise ownership
- The running processes operate on a filesystem they do not own
- Standard Unix permission checks are bypassed because processes run as root

### 2. Three-Principal Conflict

| Principal | UID | Owns | Runs | Groups |
|-----------|-----|------|------|--------|
| root | 0 | /root, /opt/claude-code, /opt/env-runner, /run/ccr, /home/user/Eden | ALL processes (PID 1, env-manager, claude) | root |
| claude | 999 | / (root fs), /home/claude | Nothing | claude (only) |
| ubuntu | 1000 | /home/ubuntu, /opt/node* | Nothing | adm, dialout, cdrom, floppy, sudo, audio, dip, video, plugdev |

The `claude` user exists with its own home directory, gitconfig, and SSH directory but runs no processes. The `ubuntu` user has extensive group memberships (including `sudo`) but also runs nothing.

### 3. Access Restrictions on Claude User

The `claude` user (uid 999) is locked out of critical system paths:

| Path | Owner | Mode | Claude Access |
|------|-------|------|---------------|
| /opt/claude-code/ | root | drwx------ (700) | None |
| /opt/env-runner/ | root | drwx------ (700) | None |
| /run/ccr/session_token | root | -rw------- (600) | None |
| /root/ | root | drwx------ (700) | None |
| /root/.claude/settings.json | root | -rw------- (600) | None |
| /root/.claude/sessions/ | root | drwx------ (700) | None |
| /etc/redis/ | redis | drwxrws--- | None |

### 4. Group Membership Gaps

The `claude` user belongs to only the `claude` group (gid 1001) and is missing from:
- `root` (gid 0) — cannot access root-owned resources
- `redis` (gid 103) — cannot access Redis config/data
- `ubuntu` (gid 1000) — cannot access ubuntu-owned toolchains
- `docker` (gid 996) — cannot access Docker
- `sudo` (gid 27) — cannot escalate privileges

Meanwhile, `ubuntu` has `sudo` group membership but runs no processes.

### 5. SUID/SGID Attack Surface

13 SUID/SGID binaries present in the VM:
- 8 SUID root: sudo, su, mount, umount, passwd, chfn, chsh, gpasswd, newgrp
- 3 SGID shadow: chage, expiry, unix_chkpwd, pam_extrausers_chkpwd
- 1 SUID root: polkit-agent-helper-1
- 1 SGID messagebus: dbus-daemon-launch-helper

These are standard Ubuntu binaries but represent privilege escalation vectors in a VM where the `claude` user could be activated.

## Impact Assessment

### Current Risk: Low
Since all processes run as root, the fractured identity model is currently moot — root bypasses all permission checks. The `claude` and `ubuntu` users are dormant.

### Potential Risk: Medium
If the platform evolves to run the claude process as the `claude` user (a reasonable security hardening step), the current permission model would break:
- Claude binary at /opt/claude-code/ would be inaccessible
- Session data at /root/.claude/ would be inaccessible  
- Auth token at /run/ccr/ would be inaccessible
- The process would own `/` but couldn't access its own code

### Privilege Confusion Risk: Medium
The existence of `ubuntu` with `sudo` group membership, combined with SUID `sudo` binary, means any process that can execute as `ubuntu` has a path to root. If file creation follows filesystem ownership (claude:ubuntu), newly created files could be group-writable by `ubuntu`.

## Recommendations

1. **Unify identity model:** Run the claude process as the `claude` user with appropriate group memberships, or remove the `claude`/`ubuntu` users entirely
2. **Fix filesystem ownership:** Root filesystem should be owned by root:root
3. **Remove unnecessary SUID binaries:** Strip SUID from binaries not needed in an ephemeral single-purpose VM
4. **Remove `sudo` group from `ubuntu`:** No user should have sudo access in an ephemeral VM running everything as root
5. **Apply least-privilege to squashfs mounts:** `/opt/claude-code/` and `/opt/env-runner/` should be world-readable (755) since they're read-only mounts

## Reproduction

```bash
# Verify filesystem ownership
stat /

# Verify process identity
ps -eo pid,user,group,comm | grep -E 'process_api|environment|claude'

# Verify claude user access
su - claude -c "ls /opt/claude-code/" 2>&1  # Permission denied
su - claude -c "cat /run/ccr/session_token" 2>&1  # Permission denied

# Verify ubuntu has sudo group
id ubuntu  # groups include sudo

# List SUID binaries
find /usr -perm -4000 -type f 2>/dev/null
```

## Tool

The `eden-access` Rust binary (included in this repository at `tools/eden-access/`) automates the audit:

```bash
cargo build --release
./target/release/eden-access audit
./target/release/eden-access identity
```

---

**Disclosure Policy:** This document is prepared for responsible disclosure to Anthropic's security team. No exploitation was attempted. All findings are from read-only observation of the runtime environment during an authorized Claude Code session.
