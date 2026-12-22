# nef-app: New Eden Framework app template

Scaffolds a production-ready app with plan, design, unit tests, agile SDLC tracking and a GitHub release pipeline, in one command.

```sh
python3 templates/nef-app/nef.py new <app-name> --dest <parent-dir> [--nef 6.7.14] [--git]
```

Requires Python 3.11+ (standard library only) and, for builds, Rust `cargo`. Tested on Linux (locally and on GitHub Actions). Windows is untested; there, use `py` in place of `python3`.

## What a scaffolded app contains

| Area | Files | Enforced by |
|---|---|---|
| Plan | `docs/PLAN.md`: goal, scope, immutable goal posts, milestones, risks | `nef post`, `verify` |
| Design | `docs/DESIGN.md`: requirements with IDs, invariants, failure modes | `verify --strict` (no `[fill in]` left at release) |
| Unit tests | `tests/*.rs`, `docs/TEST_PLAN.md` requirement-to-test map | `nef test red/green`, `story move done` |
| Agile SDLC | stories, sprints, board, points in `sdlc/lineage.jsonl` | hash-chained exclisp events, `verify` |
| Rules | NEF >= 6.7.14, no third-party crates, no floats, `EXCEPTIONS.md` | `verify` |
| CI | `.github/workflows/ci.yml` runs `nef ci` on every push | GitHub Actions |
| Deploy | `.github/workflows/release.yml` from the Run workflow button or on tag `v*`: `nef package`, then GitHub release with binary, `SHA256SUMS`, `RELEASE.json` | GitHub Actions |

The app gets its own copy of the tool at `tools/nef.py`, so it does not depend on this repository after scaffolding.

## Commands (run inside an app)

| Command | Effect |
|---|---|
| `post ID TEXT` | place a goal post; it can never be replaced |
| `story add ID TITLE --accept ... --req ... --test NAME [--points N]` | add a story in `todo` |
| `story move ID doing/review/done` | move on the board; `done` needs red then green, and its requirements in `TEST_PLAN.md` |
| `test red ID` / `test green ID` | run `cargo test NAME`; red must fail, green must pass on the same test files |
| `sprint open ID GOAL --stories A,B` / `sprint close ID` | one open sprint at a time; close records points done |
| `status` | goal posts, sprints, board |
| `verify [--strict]` | lineage, rules, traceability; `--strict` is the release gate |
| `ci` | verify, `cargo test --locked`, locked release build |
| `package [--tag vX.Y.Z]` | release gate, tests, build, `dist/` with checksums and release metadata |

## Lineage

Each SDLC change appends one line to `sdlc/lineage.jsonl`, for example:

```
..:: |S001_doing| ( AS / . \ IS ) |S001_red| ::.. .
```

Each line carries `seq`, `prev_event_sha256` and `event_sha256` (sha256 of the canonical JSON of the event without that field). `verify` fails on an edited or reordered line, a line removed mid-file, and any event committed at git HEAD that is missing or changed. Removing uncommitted trailing events cannot be detected locally; commit the lineage with each change. Each release records its lineage head in `RELEASE.json`.

## Tests

```sh
cd templates/nef-app && python3 -m unittest -v test_nef.py
```

The suite scaffolds real apps, checks every rule, and runs one story from red to green to done to a packaged release with real `cargo`. `.github/workflows/nef-template.yml` runs it on every push that touches the template.

Defaults chosen when this template was built are in `DECISIONS.md`.
