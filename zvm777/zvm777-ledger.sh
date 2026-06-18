#!/usr/bin/env bash
# zvm777-ledger — read the newest-first ledger (fsinfo header + prepended records).
# The file is already newest-first (records are prepended under the header), so this
# just verifies the magic, skips the fsinfo header, and prints the records.
#   ./zvm777-ledger.sh           pretty (live ledger only)
#   ./zvm777-ledger.sh --all     also span rotated archives (ledger.<N>.jsonl)
#   ./zvm777-ledger.sh -n 20     newest 20 only
#   ./zvm777-ledger.sh --raw     raw records (no jq)
#   ./zvm777-ledger.sh --info    just the fsinfo header (+ rotated archive count)
set -u
LEDGER="${ZVM_LEDGER:-$HOME/myagent/zvm777/ledger.jsonl}"
N=0; RAW=0; INFO=0; ALL=0
while [ $# -gt 0 ]; do
  case "$1" in -n) N="${2:-0}"; shift 2;; --raw) RAW=1; shift;; --info) INFO=1; shift;; --all) ALL=1; shift;; *) shift;; esac
done
[ -f "$LEDGER" ] || { echo "no ledger at $LEDGER" >&2; exit 1; }

hdr=$(head -n1 "$LEDGER")
field(){ printf '%s' "$hdr" | sed -n "s/.*\"$1\":\"\\?\\([^\",}]*\\)\"\\?.*/\\1/p"; }
magic=$(field magic); seq=$(field seq)
[ "$magic" = "ZVM777-LEDGER" ] || echo "warning: bad magic ($magic) — not a Zvm777 ledger" >&2
# rotated archives share this basename: ledger.<N>.jsonl (next-free-index naming).
# collect them oldest-first (sort -V) so --all reads history in archive order.
base="${LEDGER%.jsonl}"; rotated=0; archives=()
for f in "$base".[0-9]*.jsonl; do [ -e "$f" ] && { archives+=("$f"); rotated=$((rotated+1)); }; done
[ "$rotated" -gt 0 ] && IFS=$'\n' archives=($(printf '%s\n' "${archives[@]}" | sort -V)) && unset IFS
[ "$INFO" = 1 ] && { printf '%s\nrotated=%d\n' "$hdr" "$rotated"; exit 0; }

# body = records, newest-first. live ledger first; with --all, append archives
# (newest archive first) so the whole history reads newest -> oldest.
body=$(tail -n +2 "$LEDGER")                  # live ledger, already newest-first
if [ "$ALL" = 1 ] && [ "$rotated" -gt 0 ]; then
  for ((i=${#archives[@]}-1; i>=0; i--)); do
    body="$body"$'\n'"$(tail -n +2 "${archives[$i]}")"
  done
fi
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
scope="live"; [ "$ALL" = 1 ] && scope="all"
printf '\033[1m— %s  enc=utf-8 fmt=jsonl  seq=%s  \033[32mlife=%s\033[0m \033[31mdeath=%s\033[0m  (newest-first, %s)\033[0m\n' \
  "$magic" "${seq:-?}" "$life" "$death" "$scope"
# never silently hide history: if archives exist and we didn't span them, say so.
[ "$ALL" != 1 ] && [ "$rotated" -gt 0 ] && \
  printf '\033[2m  (+%d archived ledger%s not shown — pass --all to include)\033[0m\n' \
    "$rotated" "$([ "$rotated" -gt 1 ] && echo s)" >&2
