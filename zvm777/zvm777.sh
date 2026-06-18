#!/usr/bin/env bash
# Zvm777 — unified launcher.
#   ./zvm777.sh boot                  build + boot the bare-metal REPL (QEMU)
#   ./zvm777.sh swarm [tasks...]      run the parallel agent swarm
#   ./zvm777.sh stream "task"         run a single streaming agent
#   ./zvm777.sh dash                  open the live status dashboard
#   ./zvm777.sh sandbox <img>         boot a hardened ephemeral VM
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
cmd="${1:-help}"; shift || true
case "$cmd" in
  boot)
    nasm -f bin "$here/zvm777-boot.asm" -o "$here/zvm777-boot.img"
    exec qemu-system-i386 -drive format=raw,file="$here/zvm777-boot.img" ;;
  swarm)   exec node "$here/zvm777-swarm.mjs" "$@" ;;
  stream)  exec node "$here/zvm777-stream.mjs" "$@" ;;
  dash)    exec env AGENT_LOG="${AGENT_LOG:-$HOME/myagent/swarm/swarm.log}" \
             bash "$here/zvm777-dash.sh" "$@" ;;
  sandbox) exec bash "$here/zvm777-sandbox.sh" "$@" ;;
  *) echo "Zvm777 — boot | swarm | stream | dash | sandbox" ;;
esac
