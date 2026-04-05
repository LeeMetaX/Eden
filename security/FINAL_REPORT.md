                         SECURITY ASSESSMENT REPORT
                    Claude Code Remote (CCR) Platform
                         Firecracker microVM Runtime

    ═══════════════════════════════════════════════════════════════

    Document ID:        CCR-SA-2026-001
    Classification:     Responsible Disclosure
    Date:               April 5, 2026
    Version:            1.0

    Prepared by:        LeeMetaX (jljeansonne318@gmail.com)
    Assisted by:        Claude Opus 4.6 (session cse_013muCV9VGzdTqWTa73DTF5g)

    Target Platform:    Anthropic Claude Code Remote
    Target Component:   Firecracker microVM Runtime Environment
    Assessment Type:    Authorized Read-Only Observation
    Assessment Period:  April 5, 2026 (single session)

    ═══════════════════════════════════════════════════════════════


    TABLE OF CONTENTS

    1.  Executive Summary
    2.  Scope & Methodology
    3.  Platform Description
    4.  Findings Summary
    5.  Detailed Findings
        5.1  CCR-2026-001: Fractured Identity Model
        5.2  CCR-2026-002: Network Architecture Exposure
        5.3  CCR-2026-003: JWT Authentication Vulnerabilities
        5.4  CCR-2026-004: VM Image Attack Surface
        5.5  CCR-2026-005: Sensitive Data Exposure
    6.  Risk Matrix
    7.  Remediation Roadmap
    8.  Validation Results
    9.  Appendices


    ───────────────────────────────────────────────────────────────
    1.  EXECUTIVE SUMMARY
    ───────────────────────────────────────────────────────────────

    During an authorized Claude Code Remote session, a systematic
    security assessment of the runtime environment was conducted
    using read-only observation techniques. The assessment
    identified five categories of security findings across identity
    management, network architecture, authentication, platform
    hardening, and data protection.

    The most critical finding (P0) is the distribution of JWT
    authentication tokens in cleartext across 11+ environment
    variables, combined with wildcard egress permissions that allow
    any process within the VM to make authenticated requests to
    arbitrary internet hosts. This creates a supply chain attack
    vector where malicious dependencies could exfiltrate session
    credentials.

    No vulnerabilities were exploited. All findings were confirmed
    through read-only system calls (/proc, /sys, /etc filesystem
    reads, socket connection probes, environment variable
    inspection).

    A Rust-based audit tool (eden-access) was developed during the
    session to automate future assessments.


    ───────────────────────────────────────────────────────────────
    2.  SCOPE & METHODOLOGY
    ───────────────────────────────────────────────────────────────

    SCOPE:
    •   Runtime environment of a single CCR Firecracker microVM
    •   Network topology visible from within the VM
    •   Authentication tokens and credentials accessible to
        processes within the VM
    •   Filesystem permissions and data exposure
    •   Kernel and system configuration

    OUT OF SCOPE:
    •   Firecracker hypervisor security
    •   Host operating system
    •   Anthropic API backend infrastructure
    •   Other tenants' VMs
    •   Code execution exploits or privilege escalation attempts

    METHODOLOGY:
    1.  Process enumeration (ps, /proc filesystem)
    2.  User/group analysis (/etc/passwd, /etc/group, id)
    3.  Filesystem permission mapping (stat, find, ls)
    4.  Network topology discovery (socket probes, /proc/net/tcp)
    5.  Authentication token analysis (environment variables,
        JWT decode, file descriptor inspection)
    6.  Service inventory (init.d, installed packages)
    7.  Kernel configuration review (/proc/cmdline, /proc/version)
    8.  Re-validation of all findings before documentation

    TOOLS USED:
    •   eden-access (custom Rust binary, built during session)
    •   Python 3.11 (socket probes, JWT decode)
    •   Standard Unix utilities (ps, stat, mount, cat)
    •   curl, netcat (network probes)


    ───────────────────────────────────────────────────────────────
    3.  PLATFORM DESCRIPTION
    ───────────────────────────────────────────────────────────────

    HYPERVISOR:     Firecracker (Rust-based microVM manager)
    KERNEL:         Linux 6.18.5 (custom, monolithic, no modules)
    INIT:           /process_api (Rust/Tokio, 7 threads)
    RUNTIME:        Bun (JavaScript/TypeScript runtime)
    MODEL:          Claude Opus 4.6 [1M context]

    HARDWARE (virtualized):
    •   CPU:    4x Intel Xeon @ 2.10GHz
    •   RAM:    16GB (no swap)
    •   Disk:   /dev/vda ext4 252GB (root)
                /dev/vdb squashfs 61MB (claude-code, RO)
                /dev/vdc squashfs 17MB (env-runner, RO)

    NETWORK:
    •   eth0:   192.0.2.2/24 (virtio-net)
    •   GW:     192.0.2.1
    •   DNS:    8.8.8.8, 8.8.4.4
    •   Egress: Envoy proxy mesh at 21.0.0.0/24+:15004

    PROCESS TREE:
    PID 1    process_api (Rust/Tokio)
     └ 515   sh (init script)
        └ 519  environment-manager (10 threads)
           └ 533  claude/Bun (14 threads)

    All processes execute as root (uid 0).


    ───────────────────────────────────────────────────────────────
    4.  FINDINGS SUMMARY
    ───────────────────────────────────────────────────────────────

    ┌──────────────┬──────────────┬──────────┬───────────────────┐
    │ ID           │ Title        │ Severity │ Status            │
    ├──────────────┼──────────────┼──────────┼───────────────────┤
    │ CCR-2026-001 │ Identity     │ Medium   │ Confirmed Active  │
    │              │ Model        │          │                   │
    ├──────────────┼──────────────┼──────────┼───────────────────┤
    │ CCR-2026-002 │ Network      │ Med-High │ Confirmed Active  │
    │              │ Topology     │          │                   │
    ├──────────────┼──────────────┼──────────┼───────────────────┤
    │ CCR-2026-003 │ JWT Auth     │ High     │ Confirmed Active  │
    │              │ Model        │          │                   │
    ├──────────────┼──────────────┼──────────┼───────────────────┤
    │ CCR-2026-004 │ VM Attack    │ Medium   │ Confirmed Active  │
    │              │ Surface      │          │                   │
    ├──────────────┼──────────────┼──────────┼───────────────────┤
    │ CCR-2026-005 │ Data         │ Med-High │ Confirmed Active  │
    │              │ Exposure     │          │                   │
    └──────────────┴──────────────┴──────────┴───────────────────┘

    Total findings:     5 categories, 10 remediation tickets
    Critical (P0):      2 tickets (JWT distribution, egress scope)
    High (P1):          5 tickets
    Medium (P2):        2 tickets
    Low (P3):           1 ticket


    ───────────────────────────────────────────────────────────────
    5.  DETAILED FINDINGS
    ───────────────────────────────────────────────────────────────

    Full technical details for each finding are provided in
    individual disclosure documents:

    •   security/disclosures/CCR-2026-001-identity-model.md
    •   security/disclosures/CCR-2026-002-network-topology.md
    •   security/disclosures/CCR-2026-003-jwt-auth-model.md
    •   security/disclosures/CCR-2026-004-vm-architecture.md
    •   security/disclosures/CCR-2026-005-data-exposure.md

    5.1  CCR-2026-001: FRACTURED IDENTITY MODEL

        Root filesystem (/) is owned by claude:ubuntu (uid 999,
        gid 1000) while all processes execute as root (uid 0).
        Three user principals exist with no coherent access model.
        The claude user is locked out of its own code, settings,
        and session data. The ubuntu user has sudo group membership
        but runs no processes.

    5.2  CCR-2026-002: NETWORK ARCHITECTURE EXPOSURE

        The Envoy service mesh proxy is fully enumerable from
        within the VM. Port 15004 responds on every IP address
        tested in the 21.0.0.0/24 range (256 hosts) and beyond.
        Internal traffic between the VM and the Envoy proxy is
        plaintext HTTP. DNS is selectively restricted but bypassed
        by the proxy configuration.

    5.3  CCR-2026-003: JWT AUTHENTICATION VULNERABILITIES

        Two JWT tokens authenticate VM traffic: a session ingress
        token and an egress control token. The egress token is
        embedded in cleartext across 11 environment variables,
        grants wildcard host access (allowed_hosts: "*"), has
        container binding disabled, and includes the user's email
        address in its payload. Any process in the VM can harvest
        these credentials.

    5.4  CCR-2026-004: VM IMAGE ATTACK SURFACE

        The VM image contains dormant but installed services
        (Redis, PostgreSQL, Docker), 16 development toolchains,
        11 SUID binaries, and kernel build metadata exposing
        internal CI/CD infrastructure hostnames. The platform
        runs on GCP with Kubernetes orchestration (revealed by
        no_proxy configuration).

    5.5  CCR-2026-005: SENSITIVE DATA EXPOSURE

        The VM retains conversation histories from 14 prior
        sessions totaling 9.3MB of complete transcripts. All
        session data, credentials, and user code is stored on
        unencrypted ext4 filesystem. /proc is mounted without
        hidepid, allowing cross-process environment inspection.
        SSH directories exist for both root and claude users.


    ───────────────────────────────────────────────────────────────
    6.  RISK MATRIX
    ───────────────────────────────────────────────────────────────

                        LOW IMPACT    MED IMPACT    HIGH IMPACT
                       ┌────────────┬────────────┬────────────┐
    HIGH LIKELIHOOD    │            │ CCR-005    │ CCR-003    │
                       │            │ Data       │ JWT Auth   │
                       │            │ Exposure   │            │
                       ├────────────┼────────────┼────────────┤
    MED LIKELIHOOD     │ CCR-009    │ CCR-001    │ CCR-002    │
                       │ Kernel     │ Identity   │ Network    │
                       │ Metadata   │ Model      │ Topology   │
                       ├────────────┼────────────┼────────────┤
    LOW LIKELIHOOD     │            │ CCR-004    │            │
                       │            │ VM Surface │            │
                       └────────────┴────────────┴────────────┘

    Highest risk: CCR-2026-003 (JWT in env vars + wildcard egress)
    •   Likelihood: HIGH — any npm/pip install executes code with
        access to environment variables
    •   Impact: HIGH — token exfiltration enables authenticated
        requests to any internet host for up to 4 hours


    ───────────────────────────────────────────────────────────────
    7.  REMEDIATION ROADMAP
    ───────────────────────────────────────────────────────────────

    PHASE 1 — CRITICAL (Target: 1 week)
    •   TT-007: Restrict allowed_hosts from "*" to allowlist
    •   TT-003: Remove JWT from environment variables

    PHASE 2 — HIGH PRIORITY (Target: 2-3 weeks)
    •   TT-002: Restrict Envoy mesh visibility
    •   TT-005: Isolate session data to current session only
    •   TT-008: Remove PII from JWT payloads
    •   TT-010: Mount /proc with hidepid=2

    PHASE 3 — MEDIUM PRIORITY (Target: 4-6 weeks)
    •   TT-001: Unify identity model
    •   TT-006: Enable TLS between VM and Envoy
    •   TT-004: Harden VM image (remove services/toolchains)

    PHASE 4 — LOW PRIORITY (Backlog)
    •   TT-009: Strip kernel build metadata

    Full remediation details in: security/RUNBOOK.md


    ───────────────────────────────────────────────────────────────
    8.  VALIDATION RESULTS
    ───────────────────────────────────────────────────────────────

    All findings were validated twice during the session:

    Initial Discovery:  2026-04-05 ~04:00-05:00 UTC
    Re-Validation:      2026-04-05 ~07:30 UTC

    Changes observed between validations:
    •   Session JSONL files: 8 → 14 (more sessions accumulated)
    •   Conversation data: 3.4MB → 9.3MB (growth during session)
    •   Egress JWT env vars: 10 → 11 (additional YARN var)
    •   FD 3/4 (OAuth/WS auth): accessible → not accessible
        (tokens consumed or FDs closed during session)

    All five primary findings remain active and exploitable
    as of final validation.


    ───────────────────────────────────────────────────────────────
    9.  APPENDICES
    ───────────────────────────────────────────────────────────────

    A.  REPOSITORY STRUCTURE

        Eden/
        ├── security/
        │   ├── FINAL_REPORT.md          ← This document
        │   ├── RUNBOOK.md               ← Remediation runbook
        │   └── disclosures/
        │       ├── INDEX.md             ← Finding index
        │       ├── CCR-2026-001-identity-model.md
        │       ├── CCR-2026-002-network-topology.md
        │       ├── CCR-2026-003-jwt-auth-model.md
        │       ├── CCR-2026-004-vm-architecture.md
        │       └── CCR-2026-005-data-exposure.md
        └── tools/
            └── eden-access/             ← Rust audit tool
                ├── Cargo.toml
                ├── Cargo.lock
                └── src/main.rs

    B.  TOOL USAGE

        # Build auditor
        cd tools/eden-access
        cargo build --release

        # Run all audits
        ./target/release/eden-access audit
        ./target/release/eden-access identity
        ./target/release/eden-access network

    C.  DISCLOSURE TIMELINE

        2026-04-05  Discovery and documentation (this session)
        2026-04-05  Findings committed to repository
        TBD         Submission to Anthropic security team
        TBD         Vendor acknowledgment
        TBD         Remediation timeline agreed
        TBD         Fixes deployed
        TBD         Public disclosure (coordinated)

    D.  LEGAL NOTICE

        This assessment was conducted during an authorized Claude
        Code Remote session by the account holder. All observations
        were made using standard system calls available to any
        process running within the VM environment. No unauthorized
        access was attempted. No data was exfiltrated. No other
        tenants or systems were accessed.

        This document is provided for responsible disclosure
        purposes under Anthropic's security policy.


    ═══════════════════════════════════════════════════════════════
                          END OF REPORT
    ═══════════════════════════════════════════════════════════════
