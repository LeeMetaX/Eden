# Design: @@NAME@@

## Problem

[fill in]

## Definitions

| Term | Meaning | Source |
|---|---|---|
| NEF | New Eden Framework version, major.minor.patch, floor 6.7.14 | NE-VER-001 |
| [fill in] | | |

## Requirements

Each requirement has an ID. `docs/TEST_PLAN.md` maps every ID to a test.

| ID | Requirement |
|---|---|
| REQ-NEF-001 | The app identifies its NEF version and refuses to run below 6.7.14 (NE-VER-001, NE-VER-003, NE-VER-004). |
| [fill in] | |

## Architecture

[fill in] Components and how data moves between them.

## Data and interfaces

[fill in] Inputs, outputs, file formats, CLI or ABI.

## Invariants

- Integer arithmetic only (NE-INT-001).
- No third-party crates (NE-SEC-002).
- [fill in]

## Failure modes

| Failure | Detection | Response |
|---|---|---|
| NEF target below floor | `NEF_TARGET.meets_floor()` | exit code 2 |
| [fill in] | | |

## Open questions

- [fill in]
