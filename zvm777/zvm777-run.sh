#!/usr/bin/env bash
# zvm777-run — run any TASK with REAL-TIME tagged output, and record WHERE it landed
# on the append-only ledger of life, death, and order.
#   stdout -> green [OUT], stderr -> red [ERR], non-zero exit -> [PANIC] exit=N
#   every run -> one ledger record, PREPENDED newest-first under an fsinfo header
#   (magic fingerprint + encoding info + running seq). order(seq)+state(life|death).
# ledger: $ZVM_LEDGER (default ~/myagent/zvm777/ledger.jsonl)
# usage:  ./zvm777-run.sh <command...>
set -u
ts(){ date '+%H:%M:%S'; }
[ $# -eq 0 ] && { echo "usage: zvm777-run <command...>" >&2; exit 2; }

LEDGER="${ZVM_LEDGER:-$HOME/myagent/zvm777/ledger.jsonl}"
mkdir -p "$(dirname "$LEDGER")"
json_str(){ local s=${1//\\/\\\\}; s=${s//\"/\\\"}; printf '"%s"' "$s"; }

tag(){ # $1=ansi color  $2=label — stream each line live, timestamped
  local c="$1" t="$2"
  while IFS= read -r line; do
    printf '\033[%sm[%s %s]\033[0m %s\n' "$c" "$(ts)" "$t" "$line"
  done
}

start=$(date +%s%3N)
"$@" > >(tag 32 OUT) 2> >(tag 31 ERR)
rc=$?
wait
ms=$(( $(date +%s%3N) - start ))
[ "$rc" -eq 0 ] && state="life" || state="death"
[ "$rc" -ne 0 ] && printf '\033[1;41m[%s PANIC]\033[0m exit=%d\n' "$(ts)" "$rc"

# ── PREPEND to the ledger (newest-first) under the fsinfo header, atomically ──
# line 1 is the fsinfo header: magic fingerprint + encoding info + running seq.
# new records are written in front (right below the header). seq lives in the
# header so order is O(1); the whole file is rewritten via temp+rename (crash-safe),
# serialized by flock so concurrent swarm workers never collide.
# rotation: archive the ledger to ledger.<N>.jsonl (next free N) once it grows
# past ZVM_LEDGER_MAX_KB (default 512). done inside the same flock so a concurrent
# worker can never see a half-rolled file.
# positive integer only; anything else (empty, 0, "512K", "off") falls back to 512
# so a bad value can never silently disable rotation or roll on every run.
MAX_KB="${ZVM_LEDGER_MAX_KB:-512}"
case "$MAX_KB" in *[!0-9]*|"") MAX_KB=512;; 0|0[0-9]*) MAX_KB=512;; esac
[ "$MAX_KB" -ge 1 ] 2>/dev/null || MAX_KB=512
seq=$(
  exec 9>"$LEDGER.lock"; flock 9
  born=""; n=1
  if [ -f "$LEDGER" ]; then
    kb=$(( ($(wc -c < "$LEDGER") + 1023) / 1024 ))
    if [ "$kb" -ge "$MAX_KB" ]; then
      # roll to ledger.<N>.jsonl using the next FREE index — seq resets to 1 on
      # every fresh ledger, so naming by seq would clobber a prior roll. never
      # overwrite an archived ledger.
      roll=1; while [ -e "${LEDGER%.jsonl}.${roll}.jsonl" ]; do roll=$((roll+1)); done
      mv -f "$LEDGER" "${LEDGER%.jsonl}.${roll}.jsonl"      # archive; fresh ledger below
    fi
  fi
  if [ -f "$LEDGER" ]; then
    hdr=$(head -n1 "$LEDGER")
    n=$(printf '%s' "$hdr" | sed -n 's/.*"seq":\([0-9]*\).*/\1/p'); n=$(( ${n:-0} + 1 ))
    born=$(printf '%s' "$hdr" | sed -n 's/.*"born":"\([^"]*\)".*/\1/p')
  fi
  born=${born:-$(date -Is)}
  tmp="$LEDGER.$$.tmp"
  {
    printf '{"magic":"ZVM777-LEDGER","ver":1,"enc":"utf-8","fmt":"jsonl","order":"newest-first","seq":%d,"born":"%s"}\n' "$n" "$born"
    printf '{"order":%d,"ts":"%s","state":"%s","exit":%d,"ms":%d,"cmd":%s}\n' "$n" "$(date -Is)" "$state" "$rc" "$ms" "$(json_str "$*")"
    [ -f "$LEDGER" ] && tail -n +2 "$LEDGER"
  } > "$tmp"
  mv -f "$tmp" "$LEDGER"
  echo "$n"
)
printf '\033[1;34m[LEDGER]\033[0m order=%d state=%s exit=%d ms=%d (newest-first) -> %s\n' \
  "$seq" "$state" "$rc" "$ms" "$LEDGER"
exit "$rc"
