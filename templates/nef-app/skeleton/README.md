# @@NAME@@

New Eden Framework app, NEF @@NEF_TARGET@@ (floor @@NEF_MIN@@). Scaffolded @@DATE@@ by nef @@TOOL_VERSION@@.

## Layout

| Path | Purpose |
|---|---|
| `nef.toml` | app manifest: NEF floor and target, REALMS namespace, deploy target |
| `docs/PLAN.md` | goal, scope, goal posts, milestones, risks |
| `docs/DESIGN.md` | problem, definitions, requirements, invariants, failure modes, interfaces |
| `docs/TEST_PLAN.md` | requirement to test traceability |
| `docs/RUNBOOK.md` | release, verification and rollback |
| `EXCEPTIONS.md` | everything that is not std-only Rust, listed before use |
| `sdlc/lineage.jsonl` | append-only, hash-chained exclisp event log of every SDLC change |
| `src/`, `tests/` | Rust, std only, integer arithmetic only |
| `tools/nef.py` | SDLC tool (Python stdlib) |
| `.github/workflows/` | `ci.yml` on every push, `release.yml` from the Run workflow button or on tag `v*` |

## SDLC loop

```sh
python3 tools/nef.py post P001 "<measurable outcome, fixed before work starts>"
python3 tools/nef.py story add S001 "<title>" --accept "<criterion>" --req REQ-001 --test s001_ --points 3
python3 tools/nef.py sprint open SP01 "<sprint goal>" --stories S001
python3 tools/nef.py story move S001 doing
#   write tests/s001.rs with tests named s001_*; they must fail
python3 tools/nef.py test red S001
#   implement in src/
python3 tools/nef.py test green S001
python3 tools/nef.py story move S001 review
#   add REQ-001 to docs/TEST_PLAN.md
python3 tools/nef.py story move S001 done
python3 tools/nef.py sprint close SP01
python3 tools/nef.py status
```

On Windows use `py tools/nef.py ...`.

## Rules the tool enforces

- Goal posts never move: a placed post cannot be replaced, and `verify` fails if its line in `docs/PLAN.md` changes.
- Tests come first: `done` needs a failing red run, then a passing green run of the same test files.
- Every done story traces to a requirement listed in `docs/TEST_PLAN.md`.
- NEF target at or above 6.7.14; no third-party crates; no `f32`/`f64` in `src/` or `tests/`.
- `verify` fails if a line of `sdlc/lineage.jsonl` is edited, reordered or removed mid-file, or if events committed at git HEAD are missing. Removing uncommitted trailing events is not detectable locally; commit the lineage with each change, and compare `RELEASE.json` lineage heads for releases.

## Ship

```sh
python3 tools/nef.py ci          # what CI runs on every push
python3 tools/nef.py package     # release gate + dist/ with binary, SHA256SUMS, RELEASE.json
```

Then, on GitHub: Actions > release > Run workflow, on the default branch. It creates the tag and the release with its files. Do not create the release on the Releases page.

See `docs/RUNBOOK.md`.
