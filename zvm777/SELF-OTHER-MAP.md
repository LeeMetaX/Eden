# Zvm777 ↔ Self–Other Model (design lens)

A mapping of the self–other empathy framework onto the Zvm777 architecture. This is a
**design analogy**, not a neuroscience claim — used to reason about tuning *concurrency
(sharing)* against *isolation (distinction)*.

| Self–other concept | Zvm777 mechanism |
|---|---|
| Shared representation (resonance) | shared task queue, common base image, common ledger; workers co-process one problem space |
| Self–other distinction (boundary) | per-worker isolation: `cwd` separation (weak) → ephemeral VM sandbox (strong) |
| Self–other control (rTPJ / mPFC) | the orchestrator: dispatches tasks, keeps workers distinct, aggregates, resolves conflict over shared resources |
| Source-tagging ("theirs, not mine") | ledger attribution: `order(seq)` + worker + `state`; live `OUT`/`ERR` stream tags |
| **Sharing dial** | `CONCURRENCY` (N) + amount of shared writable state |
| **Distinction dial** | `SWARM_ISOLATION`: `proc` (low) → `vm` (high) |
| Personal distress / boundary collapse | `proc`-mode shared kernel: a failing/rogue worker leaks into others or shared state → cascading failure |
| Regulation (resonant *and* distinct) | hardened `vm` sandbox + atomic (`flock`) prepend ledger: high result-sharing, zero cross-contamination |

## Design principle that falls out of the mapping
As you raise the **sharing dial** (more concurrency, more shared state), raise the
**distinction dial** with it (stronger isolation). Otherwise you reproduce the system
analog of *personal distress*: one worker's failure swamps the rest instead of staying
contained.

- The **ledger is the always-on self–other tag** — every result stays attributed to its
  origin (`order` + `state`), so shared output never loses its "whose is this" label.
- The **orchestrator is the rTPJ analog** — it is what lets the swarm be highly shared
  (one queue, one ledger) *and* stay distinct (separate workers), rather than merged.

## Tuning table
| Scenario | sharing (N, state) | distinction (isolation) |
|---|---|---|
| Few trusted subtasks | low | `proc` |
| Many trusted subtasks | high | `proc` + separate `cwd` (current default) |
| Untrusted / risky / parallel writes | high | `vm` (ephemeral, sandboxed) |
