# Claude Code Behavioral Rules — User Scope

## L-001: Never read the in-flight session transcript

Claude Code writes every tool call to `~/.claude/projects/<cwd-hash>/<session-id>.jsonl` as it runs. That file is mine-while-I'm-running — its most recent entry at any moment is the `tool_use` record for the command I am currently executing.

Reading my own session JSONL back into context creates a recursive self-reference: I ingest a serialized copy of my own in-flight tool call (including every argument, every `\n`-escaped newline, every embedded literal string from my own Bash script), usually truncated mid-string by whatever pretty-printer I piped it through. Attempting to summarize that input has been demonstrated to desync my token stream and produce corrupted output — partial tokens, `�` Unicode replacement characters, fragments of words.

### The rule

When introspecting Claude Code state:

1. **Discover the current session ID** first:
   ```bash
   CURRENT_SESSION=$(jq -r .sessionId ~/.claude/sessions/$$.json 2>/dev/null)
   ```
   or walk the process tree looking for `~/.claude/sessions/<pid>.json`.

2. **Exclude that session ID** from every file enumeration, glob, `find`, `ls`, `cat`, `head`, `tail`, `grep`, and Claude Code `Read` / `Grep` / `Bash` invocation that touches `~/.claude/projects/*/`.

3. **If in doubt, don't read it.** Historical session transcripts (other session IDs) are safe. Only the in-flight one is poison.

### Enforcement

A PreToolUse hook at `~/.claude/hook-block-self-session.sh` blocks Read/Bash/Grep targeting `~/.claude/projects/*/<current-session>.jsonl` at the harness level. This rule documents *why* that hook exists so future instances don't try to disable it when it fires.

### Incident reference

2026-04-10, session `46eafc00-8c6f-4bbe-b730-2051546a5e0f`: a tree-trace Bash script globbed all `.jsonl` files in `~/.claude/projects/-home-user-Eden/`, `tail -1`'d each one, and dumped the result to `/tmp/claude-tree-trace.log`. The self-dump landed at lines 248–289 of the trace log. A subsequent Read of lines 220–440 of the trace log ingested the self-dump and produced a corrupted assistant response composed of partial-token fragments. The user flagged it; diagnosis is in `~/.claude/plans/distributed-bubbling-widget.md`.
