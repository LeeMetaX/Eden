// guest-worker.mjs — runs INSIDE the Zvm777 sandbox VM (zvm777-sandbox.sh).
// Boot hook mounts the 9p share at /mnt/io, then this reads the task, runs ONE
// Claude Agent SDK task fully autonomously, and writes result.json back to the
// share. The init script then powers off, so the ephemeral VM disappears.
//
// AUTH (important): a headless VM can't do the interactive subscription /login.
// Provide an API key in the guest — e.g. the init script sources /mnt/io/env which
// sets ANTHROPIC_API_KEY. That is metered API billing (NOT the Max subscription),
// which is also the auth Anthropic requires for any non-personal/automated use.
import fs from "node:fs";

const IO   = process.env.ZVM_IO || "/mnt/io";
const TASK = `${IO}/task.txt`;
const OUT  = `${IO}/result.json`;
const t0   = Date.now();
const write = (rec) => fs.writeFileSync(OUT, JSON.stringify(rec, null, 2));

try {
  if (!fs.existsSync(TASK)) { write({ ok: false, error: "no task.txt on share", elapsed_s: 0 }); process.exit(0); }
  const task = fs.readFileSync(TASK, "utf8").trim();
  const { query } = await import("@anthropic-ai/claude-agent-sdk");

  let tools = 0, result = "", cost = 0;
  for await (const m of query({
    prompt: task,
    options: {
      allowedTools: ["Read", "Glob", "Grep", "Bash", "Edit", "Write"], // pre-approved -> no prompts
      permissionMode: "acceptEdits",
    },
  })) {
    if (m.type === "assistant") {
      for (const b of m.message.content) if (b.type === "tool_use") tools++;
    } else if ("result" in m) {
      result = m.result ?? ""; cost = m.total_cost_usd ?? 0;
    }
  }
  write({ ok: true, task, result, tools, cost_usd: cost, elapsed_s: (Date.now() - t0) / 1000 });
} catch (e) {
  write({ ok: false, error: String(e?.message || e), elapsed_s: (Date.now() - t0) / 1000 });
}
