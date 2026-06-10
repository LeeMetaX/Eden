#!/usr/bin/env bash
# zvm777-ledger — read the newest-first ledger (fsinfo header + prepended records).
# The file is already newest-first (records are prepended under the header), so this
# just verifies the magic, skips the fsinfo header, and prints the records.
#   ./zvm777-ledger.sh           pretty
#   ./zvm777-ledger.sh -n 20     newest 20 only
#   ./zvm777-ledger.sh --raw     raw records (no jq)
#   ./zvm777-ledger.sh --info    just the fsinfo header (+ rotated archive count)
set -u
LEDGER="${ZVM_LEDGER:-$HOME/myagent/zvm777/ledger.jsonl}"
N=0; RAW=0; INFO=0
while [ $# -gt 0 ]; do
  case "$1" in -n) N="${2:-0}"; shift 2;; --raw) RAW=1; shift;; --info) INFO=1; shift;; *) shift;; esac
done
[ -f "$LEDGER" ] || { echo "no ledger at $LEDGER" >&2; exit 1; }

hdr=$(head -n1 "$LEDGER")
field(){ printf '%s' "$hdr" | sed -n "s/.*\"$1\":\"\\?\\([^\",}]*\\)\"\\?.*/\\1/p"; }
magic=$(field magic); seq=$(field seq)
[ "$magic" = "ZVM777-LEDGER" ] || echo "warning: bad magic ($magic) — not a Zvm777 ledger" >&2
# count rolled-over ledgers sharing this basename: ledger.<N>.jsonl
base="${LEDGER%.jsonl}"; rotated=0
for f in "$base".[0-9]*.jsonl; do [ -e "$f" ] && rotated=$((rotated+1)); done
[ "$INFO" = 1 ] && { printf '%s\nrotated=%d\n' "$hdr" "$rotated"; exit 0; }

body=$(tail -n +2 "$LEDGER")                  # already newest-first
[ "$N" -gt 0 ] && body=$(printf '%s\n' "$body" | head -n "$N")

if [ "$RAW" = 1 ] || ! command -v jq >/dev/null 2>&1; then
  printf '%s\n' "$body"
else
  printf '%s\n' "$body" | jq -r '
    (if .state=="life" then "[32m✓" else "[41m✗" end)
    + " order=\(.order) \(.state) exit=\(.exit) \(.ms)ms \(.ts)[0m  [2m\(.cmd)[0m"'
fi

life=$(printf '%s\n' "$body"  | grep -c '"state":"life"')  || true
death=$(printf '%s\n' "$body" | grep -c '"state":"death"') || true
printf '\033[1m— %s  enc=utf-8 fmt=jsonl  seq=%s  \033[32mlife=%s\033[0m \033[31mdeath=%s\033[0m  (newest-first)\033[0m\n' \
  "$magic" "${seq:-?}" "$life" "$death"
