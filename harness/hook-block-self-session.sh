#!/bin/bash
# PreToolUse hook: block tool calls that would read the in-flight session JSONL.
#
# Reading or cat'ing Claude Code's own currently-writing session transcript
# creates a recursive self-reference (the file contains the tool_use object
# for the command that's reading it), which desyncs the model token stream
# and produces corrupted output. This hook prevents that whole class of bug.
#
# Hook protocol: reads one JSON event from stdin, returns exit 0 to allow,
# exit 2 to block (with reason on stderr).

set -u

input=$(cat)
tool_name=$(echo "$input" | jq -r '.tool_name // empty' 2>/dev/null)

# Discover current session ID from the PID-indexed session pointer.
# Claude Code writes ~/.claude/sessions/<pid>.json when a session starts.
# Fallback: walk up the process tree looking for sessions/<pid>.json.
current_session=""
if [ -n "${CLAUDE_SESSION_ID:-}" ]; then
  current_session="$CLAUDE_SESSION_ID"
else
  pid=$$
  while [ "$pid" -gt 1 ]; do
    if [ -f "$HOME/.claude/sessions/${pid}.json" ]; then
      current_session=$(jq -r '.sessionId // empty' "$HOME/.claude/sessions/${pid}.json" 2>/dev/null)
      [ -n "$current_session" ] && break
    fi
    pid=$(awk '{print $4}' "/proc/${pid}/stat" 2>/dev/null) || break
    [ -z "$pid" ] && break
  done
fi

# If we can't determine the current session, fail open (allow).
# Better to risk the rare corruption than block every tool call on a bad hook.
[ -z "$current_session" ] && exit 0

self_jsonl_regex="/\.claude/projects/[^/]+/${current_session}\.jsonl"

block() {
  echo "[hook-block-self-session] Blocked: refusing to access the in-flight session transcript." >&2
  echo "[hook-block-self-session] Reading \$HOME/.claude/projects/*/${current_session}.jsonl creates a recursive self-reference that corrupts the generation stream." >&2
  echo "[hook-block-self-session] If you need to introspect session state, exclude the current session id ($current_session) from your glob." >&2
  exit 2
}

case "$tool_name" in
  Read)
    target=$(echo "$input" | jq -r '.tool_input.file_path // empty' 2>/dev/null)
    [ -z "$target" ] && exit 0
    if echo "$target" | grep -qE "$self_jsonl_regex"; then
      block
    fi
    ;;
  Bash)
    cmd=$(echo "$input" | jq -r '.tool_input.command // empty' 2>/dev/null)
    [ -z "$cmd" ] && exit 0
    # Block any shell command that names the current session jsonl.
    if echo "$cmd" | grep -qE "${current_session}\.jsonl"; then
      block
    fi
    ;;
  Grep)
    path=$(echo "$input" | jq -r '.tool_input.path // empty' 2>/dev/null)
    if [ -n "$path" ] && echo "$path" | grep -qE "$self_jsonl_regex"; then
      block
    fi
    ;;
esac

exit 0
