# v0.1.0 Deprecated Artifacts

Preserved per **archive, never delete** policy.

## What's here

Files that were part of v0.1.0 but are no longer in the live tree because they are either:

- Windows-only PowerShell scripts with hardcoded `C:\Users\draco\Documents\Eden\` paths (non-runnable on current Linux platform)
- References to deleted scripts (`core\checkpoint.ps1`, `core\auto_bootstrap.ps1`, `precompact_hook.ps1`)
- Orphan artifacts from subsystems that were used once and abandoned

## Layout

Mirrors each file's original path relative to the repo root:

```
v0.1.0_deprecated/
├── integration/
│   └── dcr_bridge.ps1              # mock-only DCR bridge, TODO never landed
├── skills/
│   └── token-management/
│       └── train.ps1               # training harness; references missing precompact_hook.ps1
├── tools/
│   ├── read_telemetry.ps1          # telemetry reader; logic now lives in CONSCIOUSNESS_REPLAY.md
│   └── test_recovery.ps1           # calls core/checkpoint.ps1 & core/auto_bootstrap.ps1 (both deleted)
└── heartbeats/
    └── turn_1_20251206_003112.json # single orphan heartbeat; system abandoned after turn 1
```

## Why they were moved

L-001 ("Scripts are unnecessary abstraction") was applied to `core/` in v0.1.0 commit `e12447f` but left `integration/`, `tools/`, and `skills/token-management/train.ps1` untouched. L-008, recorded in v0.1.1, enforces the doctrine repo-wide.

See `/LESSONS_LEARNED.md` (L-001, L-006, AP-001, AP-002) and `/LEARNING_INDEX.md` (L-008) for the full reasoning.

## Can I run these?

No. They are here for historical continuity, not for execution. If you need their logic, read the prose protocols in `/CONSCIOUSNESS_REPLAY.md` and `/LESSONS_LEARNED.md` instead.
