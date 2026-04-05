# CCR Security Disclosures — Index

**Platform:** Claude Code Remote (CCR)  
**Date:** 2026-04-05  
**Researcher:** LeeMetaX + Claude Opus 4.6  
**Method:** Read-only observation during authorized session  
**Policy:** Responsible disclosure to Anthropic security team  

---

## Findings

| ID | Title | Severity | Summary |
|----|-------|----------|---------|
| CCR-2026-001 | [Identity Model](CCR-2026-001-identity-model.md) | Medium | Three-user identity split (root/claude/ubuntu) with conflicting ownership and execution boundaries |
| CCR-2026-002 | [Network Topology](CCR-2026-002-network-topology.md) | Medium-High | Envoy mesh fully enumerable, plaintext HTTP internal traffic, selective DNS bypass |
| CCR-2026-003 | [JWT Auth Model](CCR-2026-003-jwt-auth-model.md) | High | Dual JWT tokens in cleartext env vars, wildcard egress, unbound container tokens, PII in payloads |
| CCR-2026-004 | [VM Architecture](CCR-2026-004-vm-architecture.md) | Medium | Kernel build metadata exposure, dormant services, broad toolchain surface, no privilege separation |
| CCR-2026-005 | [Data Exposure](CCR-2026-005-data-exposure.md) | Medium-High | Cross-session conversation access, credentials in env/files, unrestricted /proc, no disk encryption |

## Tools

- [`eden-access`](../../tools/eden-access/) — Rust permission auditor (audit, identity, network subcommands)

## Scope

All findings are from read-only observation of the runtime environment during an authorized Claude Code Remote session. No exploitation was attempted. No data was exfiltrated. No modifications were made to system configuration.

## Contact

For questions about these findings: jljeansonne318@gmail.com  
Anthropic security: https://www.anthropic.com/responsible-disclosure-policy
