# harness/

Archival snapshot of selected files from `~/.claude/` (the Claude Code user-scope
config directory) for this sandbox. The live operational copies live in
`~/.claude/` on the box where this repo is checked out; the files here are a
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

- `~/.claude.json` and `~/.claude/backups/` — credentials/state
- `~/.claude/projects/*/*.jsonl` — session transcripts (sensitive)
- `~/.claude/sessions/*.json` — ephemeral PID pointers
- `~/.claude/session-env/*/` — ephemeral per-session env
- `~/.claude/shell-snapshots/*.sh` — shell history (potentially sensitive)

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
