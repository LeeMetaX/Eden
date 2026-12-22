# Decisions

Defaults chosen when the template was built (2026-11-24). Each one can be changed; open items wait on the owner.

| ID | Decision | Basis |
|---|---|---|
| D1 | Apps are Rust, `std` only, no third-party crates. | New Eden Platform Spec A-05, NE-SEC-002; exclisp EXCEPTIONS.md rule |
| D2 | The SDLC tool is Python 3.11+ standard library, listed as exception E3 in each app. | exclisp keeps its runners and lineage tools in stdlib Python until ported |
| D3 | NEF floor 6.7.14, compared as three integers, major then minor then patch. | NE-VER-001, NE-VER-003, NE-HOST-001; Q-01 answered |
| D4 | The NEF version byte encoding (NE-VER-002) is not used. | Q-15 is open |
| D5 | SDLC state lives only in `sdlc/lineage.jsonl`, an append-only, hash-chained exclisp event log; the board is a replay of it. | exclisp awaken lineage design; Eden L-003 (git is the substrate) |
| D6 | Event ids use letters, digits and `_` only. | the stricter exclisp validator matches `\w+` |
| D7 | Red before green: the red run must fail, the green run must pass at least one test, both on the same test-file hash. | exclisp council rule (tests written failing first); X9 note that a retroactive red does not prove order |
| D8 | Goal posts cannot be replaced, and their lines in `docs/PLAN.md` are checked against the lineage. | "The Goal Post can NEVER be moved once placed" (OneDrive LETTER_TO_NEXT_TURNS.md) |
| D9 | Deploy target is a GitHub release built by Actions from the Run workflow button or on tag `v*`, with `SHA256SUMS` and `RELEASE.json`. | apps live on GitHub; needs no secret beyond the workflow token |
| D10 | Placeholders use `@@NAME@@`, so `${{ ... }}` in workflows is untouched. | tested in `test_nef.py` |
| D11 | Board states are todo, doing, review, done; one open sprint at a time; points are integers. Moving a story from review back to doing clears its green run. | standard Scrum/Kanban flow |
| D12 | `verify` checks that events committed at git HEAD are still present and unchanged; uncommitted trailing events are not anchored. | git is the substrate (Eden L-003) |
| D13 | Skeleton files are forced to LF (`.gitattributes`) so test-file hashes match across checkouts. | red/green hash comparison |
| D14 | `release.yml` creates the tag and the release itself; a release is never made on the Releases page. | aeon v0.1.0 was published by hand first, so it was locked with no files |

## Open

- SDV 7.3.31d mapping between "Selena Dawn" and "System Directives Version" (see Eden `namespaces/REALMS/namespace.json`). Apps record `sdv = "7.3.31d"` only.
- Other deploy targets (Vercel, containers, bare metal per the platform spec) are not built in.
