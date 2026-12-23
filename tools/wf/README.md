# wf — local workflow orchestrator and ultracode harness

Replaces two capabilities the harness no longer provides:

- **The Workflow tool** (in-runtime orchestrator, removed) — `wf` owns the plan, phase ledger, schema check, finding-dedup signatures, and manifest. The main-loop agent (Claude) owns spawning, because only it can invoke the `Agent` tool.
- **Ultracode mode** (server flag, now off) — enabled per plan via `ultracode = true`. When on, every plan wave that produces findings is followed by a verify wave (two lenses per finding by default), each plan phase can run a loop-until-dry discovery after verify, and a completeness critic runs at the end.

## File protocol

```
<run-dir>/
  plan.toml                 # the plan, copied here by `wf plan`
  state.json                # run state ledger, written by every `wf` call
  wave-000/
    manifest.json           # the agents Claude should spawn next
    results/
      00-<agent-id>.json    # each agent's result, written by Claude at the manifest's `result_file`
  wave-001/ ...
  report.md                 # written by `wf report`
```

`wf` writes `manifest.json` and `state.json`. Claude writes the result files under `results/`. Nothing else is shared.

## Round trip

```bash
wf plan path/to/plan.toml ./run           # emits wave-000/manifest.json
# Claude reads wave-000/manifest.json, spawns the agents in parallel,
# writes each one's reply to the `result_file` path the manifest gives it.
wf advance ./run                           # reads wave-000, emits wave-001
# Repeat until `wf advance` prints "plan finished".
wf report ./run                            # renders ./run/report.md
```

`Agent` is called by Claude in parallel: one assistant message with multiple `Agent` tool-use blocks (independent calls run concurrently per the harness).

## Plan format

```toml
name = "socket-surface-check"
description = "Passive read-only check of /tmp/cc-socks/<pid>.sock"
ultracode = true

[rules]
lenses           = ["reproduce", "refute"]   # verifiers run per finding when ultracode = true
discovery_rounds = 3                          # loop-until-dry cap per plan phase
dry_streak       = 2                          # end discovery after N consecutive empty rounds
critic           = true                       # append a completeness critic at the end
findings_path    = "$.checks"                 # where a result's findings array lives

[[phases]]
name = "Survey"

[[phases.agents]]
id = "exposure"
prompt = "Dimension: filesystem exposure. Check owner/group/mode of ..."
schema = "checks"

[[phases.agents]]
id = "listener"
prompt = "Dimension: listener and peers. Decode /proc/net/unix rows ..."
schema = "checks"

[schemas.checks]
required = ["checks"]
```

## State machine

Each plan phase runs in this order when `ultracode = true`:

```
Plan wave        → finds items
  ↓ (if findings_count > 0)
Verify wave      → reproduce + refute (and any other lens you list) per finding
  ↓ (if rules.discovery_rounds > 0)
Discovery wave 1 → re-issues same prompts with "look for NEW items" nudge
  ↓ (if new findings)   ↓ (if no new findings)
  Verify              dry_count += 1
  ↓                   ↓ (when dry_count >= rules.dry_streak)
Discovery wave 2    stop discovery, go to next plan phase
...
```

At the end of all plan phases, a Critic wave summarises the inventory and asks what wasn't covered.

A plain plan (`ultracode = false`) runs phases top-to-bottom with no verify, no discovery, and no critic.

## Result conventions

- An agent's result is a JSON object. For unschematised agents `{"text": "..."}` is fine.
- A `checks` array (under the `findings_path`) is expected to contain objects with a `result` field valued `"finding"`, `"info"`, or `"pass"`. Only `"finding"` items trigger a verify wave under ultracode.
- A verifier returns `{confirmed, observed, reasoning, severity}`. `confirmed = true` counts the finding as surviving the lens.
- Findings are deduplicated via a canonical-JSON FNV-1a signature, within a wave and across waves; the same finding reported twice (even in different key order) counts once.
- `wf advance` stops with an error if any result in the wave is missing, is not valid JSON, or lacks a required key. Nothing is recorded: supply the result and run it again.

## What `wf` does NOT do

- **Spawn agents.** Claude does that; `wf` only writes the manifest.
- **Call the Anthropic API directly.** Credentials stay with Claude.
- **Enforce deep JSON Schema.** Only required top-level keys are checked; the agent's own prompt should carry the schema contract. Deeper validation is the cost of not running an in-runtime tool.
- **Rewrite history.** Each wave is append-only on disk; discarded plans stay for post-mortem.

## Build and install

```bash
cd tools/wf
cargo build --release          # produces target/release/wf
./target/release/wf --help

# Convenience: symlink into PATH
ln -sfn "$(pwd)/target/release/wf" ~/.local/bin/wf
```

Dependencies are caret-pinned in `Cargo.toml`. `Cargo.lock` is committed; same input → byte-identical binary. First build fetches crates from crates.io (goes through the agent proxy in this environment).

## Tests

```bash
cargo test                      # signature stability, and advance on whole runs in a temp dir
```
