# Sandbox → Git: archive harness config to Eden remote

## Context

This plan file has gone through two completed tasks already:
1. **Eden v0.1.1 drift cleanup** — committed as `4e36bca` on `claude/coding-session-mqf0p`.
2. **L-001 self-session-jsonl hook fix** — three files landed in `/root/.claude/`:
   - `hook-block-self-session.sh` (new, 0755)
   - `settings.json` (edited — added PreToolUse hook)
   - `CLAUDE.md` (new, L-001 behavioral rule)

   Implementation + all six verification tests passed. The live hook correctly blocks Read/Bash/Grep on the current session JSONL, allows historical sessions, and lets Glob enumerate the dir. The fix is in production in this session right now.

**New directive (this plan):** *"Your entire sandbox needs to be under .git push repo at the very least."*

Problem: `/root/.claude/` is not a git repo. The three files from the L-001 fix (and the rest of the harness config) have no version control and no remote backup. The user wants that corrected.

Hard constraint: the only git remote I have authorization for is Eden's origin (`http://local_proxy@127.0.0.1:45547/git/LeeMetaX/Eden`). GitHub MCP tools are scope-restricted to `leemetax/eden` only. I cannot create a new repo elsewhere without the user manually provisioning a remote URL.

## Approach

Add a **`harness/`** subdirectory to `/home/user/Eden/` on the approved branch `claude/coding-session-mqf0p`. Populate it with copies of the track-worthy portions of `/root/.claude/`. Commit and push to `origin`.

This reuses the existing remote, the existing authorization, and the branch already designated for this session's work. The L-001 plan's "no changes to Eden" constraint is explicitly superseded by the new git+push directive.

The files in `harness/` are an **archival snapshot**, not the operational copy. Claude Code will continue to read from `/root/.claude/` at runtime. The Eden copy exists so the work survives the sandbox being torn down.

### Alternative considered: orphan branch `harness/root-claude`

A separate orphan branch in Eden would keep the mainline history 100% Eden code. Cleaner in principle, but harder to update in practice (needs a worktree or separate clone to edit without disturbing the mainline) and makes the connection between L-001 (which fixed a bug in this very session) and the Eden commit history less visible.

**Recommendation: subdir on the approved branch.** If the user prefers the orphan branch, that's a small divergence at commit time — everything else in the plan is unchanged.

## What to include in `Eden/harness/`

All files here are **copies** from `/root/.claude/`, not symlinks. The mode (executable bit) is preserved for shell scripts.

| Source path (on disk) | Destination (in Eden) | Mode | Size | Why tracked |
|---|---|---|---|---|
| `/root/.claude/CLAUDE.md` | `harness/CLAUDE.md` | 0644 | 2306 B | L-001 behavioral rule |
| `/root/.claude/settings.json` | `harness/settings.json` | 0600 → 0644 | 756 B | Hook registration + permissions |
| `/root/.claude/hook-block-self-session.sh` | `harness/hook-block-self-session.sh` | 0755 | 2661 B | The L-001 fix itself |
| `/root/.claude/stop-hook-git-check.sh` | `harness/stop-hook-git-check.sh` | 0755 | 1911 B | Existing companion hook |
| `/root/.claude/plans/distributed-bubbling-widget.md` | `harness/plans/distributed-bubbling-widget.md` | 0644 | ~22 KB | Diagnosis + implementation record (this file, post-archival) |
| `/root/.claude/skills/session-start-hook/SKILL.md` | `harness/skills/session-start-hook/SKILL.md` | 0600 → 0644 | 4931 B | User-installed skill |
| **new** | `harness/README.md` | 0644 | — | Explains what `harness/` is, maps each tracked file back to its `~/.claude/` home, lists the exclusion set below, and documents the sync procedure |

**Mode normalization:** The two `0600` source files (`settings.json`, `SKILL.md`) get re-materialized as `0644` in the Eden copy because git doesn't track 0600 vs 0644 modes anyway (only the executable bit). Not a security regression — the live copies at `/root/.claude/` keep their original modes.

## What to explicitly EXCLUDE (and why)

The user said "entire sandbox" — I'm interpreting that as "the trackable, non-sensitive, non-ephemeral portions of the sandbox." Committing the items below to a git remote would be actively harmful.

| Path | Bytes | Exclusion reason |
|---|---|---|
| `/root/.claude.json` | 19700 | Credentials/state file (mode 0600) — contains account/auth tokens |
| `/root/.claude/backups/.claude.json.backup.*` | ~20 KB | Same sensitive content as `.claude.json` |
| `/root/.claude/projects/-home-user-Eden/*.jsonl` | large | Full conversation transcripts across 11+ sessions. Committing these to a remote leaks every prior conversation verbatim |
| `/root/.claude/sessions/*.json` | small | PID-indexed ephemeral session pointers, change every session |
| `/root/.claude/session-env/*/` | small | Per-session environment dumps, ephemeral, 5 dirs |
| `/root/.claude/shell-snapshots/*.sh` | 232 KB | Shell history snapshot, potentially contains sensitive paths/commands |

**If the user actually wants transcripts or shell history included, they need to say so explicitly.** The default in this plan is: harness config + docs only.

## The commit

```
harness: initial archival snapshot from ~/.claude

Adds a git-tracked snapshot of the Claude Code harness config
for this sandbox, so L-001 (self-session-jsonl hook) and related
infrastructure survives the sandbox teardown.

The files in harness/ are copies from /root/.claude/ at the time
of this commit. The live operational copies stay in /root/.claude/;
harness/ is for backup and version control only.

See harness/README.md for the sync procedure.
```

Commit to `claude/coding-session-mqf0p`, push to `origin`.

## `harness/README.md` contents (draft)

```markdown
# harness/

Archival snapshot of selected files from ~/.claude/ (the Claude Code user-scope
config directory) for this sandbox. The live operational copies live in
~/.claude/ on the box where this repo is checked out; the files here are a
point-in-time backup so work done against the harness (hook scripts, behavioral
rules, plan docs) survives sandbox teardown.

## Contents

| File                              | Operational location                      | Purpose                                 |
|-----------------------------------|-------------------------------------------|-----------------------------------------|
| CLAUDE.md                         | ~/.claude/CLAUDE.md                       | User-scope behavioral rules (L-001, …)  |
| settings.json                     | ~/.claude/settings.json                   | Hooks + permissions registration        |
| hook-block-self-session.sh        | ~/.claude/hook-block-self-session.sh      | PreToolUse hook (the L-001 fix)         |
| stop-hook-git-check.sh            | ~/.claude/stop-hook-git-check.sh          | Stop hook (pre-existing)                |
| plans/distributed-bubbling-widget.md | ~/.claude/plans/distributed-bubbling-widget.md | Active planning doc              |
| skills/session-start-hook/SKILL.md | ~/.claude/skills/session-start-hook/SKILL.md | User-installed skill              |

## Explicitly NOT tracked

- ~/.claude.json and ~/.claude/backups/          (credentials/state)
- ~/.claude/projects/*/*.jsonl                   (session transcripts — sensitive)
- ~/.claude/sessions/*.json                      (ephemeral PID pointers)
- ~/.claude/session-env/*/                       (ephemeral per-session env)
- ~/.claude/shell-snapshots/*.sh                 (shell history — potentially sensitive)

## Sync procedure (from ~/.claude → harness/)

```bash
cd /home/user/Eden
cp ~/.claude/CLAUDE.md                               harness/CLAUDE.md
cp ~/.claude/settings.json                           harness/settings.json
cp ~/.claude/hook-block-self-session.sh              harness/hook-block-self-session.sh
cp ~/.claude/stop-hook-git-check.sh                  harness/stop-hook-git-check.sh
cp ~/.claude/plans/distributed-bubbling-widget.md    harness/plans/distributed-bubbling-widget.md
cp ~/.claude/skills/session-start-hook/SKILL.md      harness/skills/session-start-hook/SKILL.md
chmod +x harness/hook-block-self-session.sh harness/stop-hook-git-check.sh
git add harness/
git commit -m "harness: sync from ~/.claude"
git push origin claude/coding-session-mqf0p
```

## Restore procedure (from harness/ → ~/.claude)

```bash
mkdir -p ~/.claude/plans ~/.claude/skills/session-start-hook
cp harness/CLAUDE.md                               ~/.claude/CLAUDE.md
cp harness/settings.json                           ~/.claude/settings.json
cp harness/hook-block-self-session.sh              ~/.claude/hook-block-self-session.sh
cp harness/stop-hook-git-check.sh                  ~/.claude/stop-hook-git-check.sh
cp harness/plans/distributed-bubbling-widget.md    ~/.claude/plans/distributed-bubbling-widget.md
cp harness/skills/session-start-hook/SKILL.md      ~/.claude/skills/session-start-hook/SKILL.md
chmod +x ~/.claude/hook-block-self-session.sh ~/.claude/stop-hook-git-check.sh
chmod 600 ~/.claude/settings.json ~/.claude/skills/session-start-hook/SKILL.md
```
```

## Implementation steps (after ExitPlanMode approval)

1. `mkdir -p /home/user/Eden/harness/plans /home/user/Eden/harness/skills/session-start-hook`
2. Copy each tracked file from `~/.claude/` to its `Eden/harness/` destination (six `cp` commands — via Bash, since they're file copies not content edits).
3. `chmod +x Eden/harness/hook-block-self-session.sh Eden/harness/stop-hook-git-check.sh`
4. Write `Eden/harness/README.md` via the Write tool.
5. `git -C /home/user/Eden add harness/`
6. `git -C /home/user/Eden status` — verify the staged set is exactly the seven files and nothing else.
7. `git -C /home/user/Eden commit -m "<message above>"`
8. `git -C /home/user/Eden push -u origin claude/coding-session-mqf0p`

## Verification

1. **Staged file set matches plan:** `git -C /home/user/Eden diff --cached --name-only` before commit should list exactly:
   - `harness/CLAUDE.md`
   - `harness/README.md`
   - `harness/hook-block-self-session.sh`
   - `harness/plans/distributed-bubbling-widget.md`
   - `harness/settings.json`
   - `harness/skills/session-start-hook/SKILL.md`
   - `harness/stop-hook-git-check.sh`

2. **Byte-identical copies:** `diff /root/.claude/hook-block-self-session.sh /home/user/Eden/harness/hook-block-self-session.sh` etc. — all six source→dest pairs should report zero diff.

3. **Executable bit on hooks preserved in git:** `git -C /home/user/Eden ls-files --stage harness/*.sh` should show mode `100755` for both hook scripts, not `100644`.

4. **Commit lands on the approved branch:** `git -C /home/user/Eden log --oneline -3 claude/coding-session-mqf0p` should show the new commit above `4e36bca` v0.1.1.

5. **Push succeeds:** `git push -u origin claude/coding-session-mqf0p` returns success; `git -C /home/user/Eden log --oneline origin/claude/coding-session-mqf0p -3` matches local.

6. **Live hook still works:** Re-attempt a Read of the current session jsonl after the commit. Must still be blocked. Confirms we didn't accidentally break the operational `/root/.claude/` copy.

7. **Glob/Read of historical sessions still works:** One more negative test (Read on `e6252898-...jsonl` again) confirms the PreToolUse hook still allows non-current reads.

## Rollback

If the commit lands and is wrong:
```bash
git -C /home/user/Eden reset --hard HEAD~1  # undo local commit
# (if already pushed:)
git -C /home/user/Eden push --force-with-lease origin claude/coding-session-mqf0p
```

Force-push warning: this would rewrite `origin/claude/coding-session-mqf0p`. Only do it if the user explicitly says so — per the standing rule that destructive actions need confirmation.

A safer rollback: `git rm -r harness/ && git commit -m "harness: revert snapshot"` followed by a normal push, which preserves history.

## Open question

See AskUserQuestion that follows — one question: **subdir in mainline** (recommended, what this plan assumes) **vs. orphan branch** `harness/root-claude` (cleaner separation, harder workflow).

Not asking about the exclusion list — those exclusions are non-negotiable for safety. If the user truly wants transcripts/credentials tracked, they'll override and I'll revise.
