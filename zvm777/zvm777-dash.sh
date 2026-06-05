#!/usr/bin/env bash
# dash.sh — live status dashboard for the Termux/proot setup, built on tmux.
# Splits the screen into live panes that refresh on their own:
#   ┌───────────────┬───────────────┐
#   │ system stats  │ claude/agent  │   (top)
#   ├───────────────┴───────────────┤
#   │ your shell                    │   (bottom)
#   └───────────────────────────────┘
# usage:  bash dash.sh            (Ctrl-b then d to detach; `tmux attach -t dash` to return)
set -euo pipefail
command -v tmux >/dev/null || { echo "installing tmux..."; (apt install -y tmux || pkg install -y tmux); }

LOG="${AGENT_LOG:-$HOME/myagent/agent.log}"   # tail this; point AGENT_LOG elsewhere if you like
mkdir -p "$(dirname "$LOG")"; touch "$LOG"
S=dash
tmux has-session -t $S 2>/dev/null && { tmux attach -t $S; exit 0; }

# pane 0: live system stats, ~1s refresh, no extra deps
tmux new-session -d -s $S -n live \
  'while :; do clear; \
     printf "── SYSTEM ──  %s\n\n" "$(date "+%H:%M:%S")"; \
     printf "up:   %s\n" "$(uptime -p 2>/dev/null || uptime)"; \
     printf "load:%s\n" "$(cut -d" " -f1-3 /proc/loadavg)"; \
     printf "mem:  %s\n" "$(free -h 2>/dev/null | awk "/Mem:/{print \$3\" / \"\$2}")"; \
     printf "proc: %s running\n" "$(ps -e --no-headers 2>/dev/null | wc -l)"; \
     printf "\n── claude ──\n"; \
     (claude --version 2>/dev/null || echo "claude: not on PATH"); \
     sleep 1; done'

# pane 1 (right): live agent/install log
tmux split-window -h -t $S "printf '── AGENT LOG (%s) ──\n' \"$LOG\"; tail -n 200 -f \"$LOG\""

# pane 2 (bottom, full width): an actual working shell
tmux select-pane -t $S:0.0
tmux split-window -v -t $S "exec ${SHELL:-bash}"
tmux select-layout -t $S main-horizontal >/dev/null

tmux select-pane -t $S:0.2
tmux attach -t $S
