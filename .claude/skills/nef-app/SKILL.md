---
name: nef-app
description: Scaffold, plan, design, test, track and deploy an app in the New Eden Framework using the Eden template at templates/nef-app (Rust std-only app, immutable goal posts, red-then-green unit tests, hash-chained agile SDLC log, GitHub Actions CI and tag-driven GitHub release). Use when asked to create, plan, track, test or ship a New Eden app.
---

# nef-app

Template and tool: `templates/nef-app/` in the Eden repository (`README.md` there has the full command table).

## Create an app

```sh
python3 templates/nef-app/nef.py new <name> --dest <parent-dir> --git
cd <parent-dir>/<name>
python3 tools/nef.py ci
```

`<name>`: lowercase letters, digits, `-`, `_`. `--nef X.Y.Z` sets the NEF target (floor 6.7.14).

## Work loop (inside the app)

1. Fill `docs/PLAN.md` and `docs/DESIGN.md` (replace every `[fill in]`).
2. `python3 tools/nef.py post P001 "<measurable outcome>"`: place goal posts before work. They never move.
3. `python3 tools/nef.py story add S001 "<title>" --accept "<criterion>" --req REQ-001 --test s001_ --points N`
4. `python3 tools/nef.py sprint open SP01 "<goal>" --stories S001`
5. `story move S001 doing`, write `tests/s001.rs` with tests named `s001_*`, then `test red S001` (must fail).
6. Implement in `src/`, then `test green S001` (must pass; test files unchanged since red).
7. `story move S001 review`, add `REQ-001` to `docs/TEST_PLAN.md`, then `story move S001 done`.
8. `sprint close SP01`, `status`.

## Ship

1. `python3 tools/nef.py package --tag v<version>` (release gate: strict verify, tests, locked build, `dist/`).
2. Merge to the default branch. The user then clicks Actions > release > Run workflow on GitHub; `.github/workflows/release.yml` creates the tag and the GitHub release with its files. From a clone, `git tag v<version> && git push origin v<version>` does the same.
3. Never create the release on the Releases page: the workflow then fails, and with immutable releases on, that version is locked without files.

Starting the release workflow, pushing tags and publishing releases are outward-facing: confirm with the user first.

## Rules

- Never edit `sdlc/lineage.jsonl` by hand; every change goes through `tools/nef.py`.
- No third-party crates, no `f32`/`f64`, NEF target >= 6.7.14.
- List anything that is not std-only Rust in the app's `EXCEPTIONS.md` before use.
- Report `verify` failures as they are; do not work around them.
