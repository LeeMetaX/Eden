# Zvm777

A hardened, sandboxed **swarm orchestrator** for Claude Agent SDK workers, with a
bare-metal REPL and real-time status, built to run on constrained hardware (Termux /
proot on Android, or any Linux/KVM host). The name reads as **Z + VM** — the ephemeral
QEMU sandbox is the core of the project.

© JLJ Consulting LLC. Copyright reserved; patents pending. **Not for immediate release.**

## Components

| Component | File | What it is |
|---|---|---|
| `Zvm777-boot` | `zvm777-boot.asm` | bare-metal 512-byte REPL with a live VGA status bar |
| `Zvm777-sandbox` | `zvm777-sandbox.sh` | hardened, ephemeral QEMU VM (snapshot, NAT/offline, seccomp, 9p share) |
| `Zvm777-swarm` | `zvm777-swarm.mjs` + `tasks.txt` | N parallel agent workers over a task queue, live board |
| `Zvm777-stream` | `zvm777-stream.mjs` | single agent, live streaming progress |
| `Zvm777-dash` | `zvm777-dash.sh` | real-time terminal status dashboard (tmux) |
| `Zvm777-guest` | `guest-worker.mjs` + `zvm777-guest.start` | in-VM worker that closes the `vm`-mode loop |
| launcher | `zvm777.sh` | `boot \| swarm \| stream \| dash \| sandbox` |

## Quickstart

```bash
# deploy: drop this folder at ~/myagent  (the swarm/sandbox resolve paths there)
cd ~/myagent && chmod +x zvm777.sh

# fast path — in-process swarm (needs the Agent SDK installed + `claude` logged in)
./zvm777.sh swarm "list files and summarize" "count lines in package.json"

# bare-metal REPL
./zvm777.sh boot

# hardened single VM (after building the base image, below)
./zvm777.sh sandbox agent.qcow2
```

## Isolation modes (swarm)

- `SWARM_ISOLATION=proc` (default): in-process workers, isolated by working dir. Fast.
  Uses your **Max subscription** via `claude` login — **personal use only**.
- `SWARM_ISOLATION=vm`: one ephemeral QEMU VM per worker (real kernel isolation).
  Slow under TCG on a phone; intended for a KVM host. Closed-loop via `Zvm777-guest`.

### Closing the `vm` loop (bake into the base image once)

```bash
# inside the base image (Alpine), with nodejs + the Agent SDK installed:
cp guest-worker.mjs        /root/guest-worker.mjs
cp zvm777-guest.start      /etc/local.d/zvm777.start
chmod +x /etc/local.d/zvm777.start
rc-update add local        # run local.d hooks at boot
poweroff
```
After that, `SWARM_ISOLATION=vm ./zvm777.sh swarm ...` works: the host writes
`task.txt` to a per-worker 9p share, the VM boots → mounts it → runs one task →
writes `result.json` → powers off. See `guest-worker.mjs` header for the **API-key**
auth note (headless VMs can't use subscription login).

## Auth & terms (read before publishing)

- `proc` mode on your subscription = **personal use only**; concurrent workers draw
  harder on the Agent SDK credit.
- Any product offered to others must use **`ANTHROPIC_API_KEY`** under Anthropic's
  commercial terms — subscription login is not permitted for third-party products.

## Verification

See `VERIFY.md` for the on-device runbook and the Agent SDK credit steps.
