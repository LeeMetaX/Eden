# Test plan: @@NAME@@

Rule: every story test is written first and recorded failing (`nef test red`), then passing (`nef test green`). A story cannot reach `done` without both, in that order, on the same test files.

| Requirement | Test | Kind | Notes |
|---|---|---|---|
| REQ-NEF-001 | `tests/nef_version.rs` (`nef_*`) | unit | baseline shipped by the template, not part of a story |

Add one row per requirement a story traces to.
