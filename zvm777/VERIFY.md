# Zvm777 — On-Device Verification Runbook

These steps run on YOUR device/account — I can't run them from here. Today is
2026-06-04; note the credit timing below.

## 1. Prereqs (in proot Ubuntu)
```bash
cd ~/myagent
node -v && npm ls @anthropic-ai/claude-agent-sdk   # SDK present
claude --version                                   # CLI present (trusted install)
claude                                             # /login -> Claude subscription (Max)
```

## 2. Verify `proc` mode (the real agent loop)
```bash
chmod +x zvm777.sh
printf 'List files here and summarize.\nCreate hello.txt with the date.\n' > tasks.txt
CONCURRENCY=2 ./zvm777.sh swarm
```
PASS when: the live board shows workers move `▶init → →tool → ✓done`, then a summary
prints with a non-zero `$cost`, and `~/myagent/swarm/results/*.json` contain real
`result` text. (If it hangs at start, you're not logged in — redo step 1.)

## 3. Verify the single streamer (optional)
```bash
./zvm777.sh stream "find any TODO comments and list them"
```
PASS when: you see timestamped `→ tool` / `✓` lines and a final `● done · $cost`.

## 4. Verify `vm` mode (optional, after baking the base image — see README)
```bash
SWARM_ISOLATION=vm VM_IMG=~/myagent/agent.qcow2 ./zvm777.sh swarm "echo hello from the VM"
```
PASS when: a VM boots, `swarm/worker-0/io/result.json` appears with `ok:true`, the VM
powers off on its own. (No image yet → clean "base image not found" message — expected.)

## 5. Agent SDK credit — HONEST status
- The credit **opt-in goes live June 15, 2026**. As of today (June 4) you cannot claim
  it yet; until then, subscription SDK usage counts against your normal interactive limits.
- It requires a **one-time opt-in** in your Anthropic account; after that it refreshes monthly.
- **Amount scales with your plan.** The widely-quoted **$200/mo** figure is the **Max 20x**
  tier. You mentioned a **$100/mo (Max 5x)** plan — your credit will be the Max 5x amount,
  which is lower than $200. Confirm the exact figure on the claim screen.
- When it runs out: requests stop until refresh, unless you've enabled pay-as-you-go usage credits.

### To claim (on/after June 15)
1. Anthropic account → plan/billing → Agent SDK credit → opt in once.
2. Re-run step 2 above; SDK usage then draws from the credit instead of interactive limits.
3. Reference: https://support.claude.com/en/articles/15036540-use-the-claude-agent-sdk-with-your-claude-plan
