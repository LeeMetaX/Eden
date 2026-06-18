// swarm.mjs — orchestrate a SWARM of Claude Agent SDK workers over a task queue,
// with a live aggregated status board. Reuses the event-parsing/formatting approach
// from agent-stream.mjs (kept inline so this file runs standalone).
//
//   node swarm.mjs "task A" "task B" ...     # tasks from argv
//   node swarm.mjs                           # else ~/myagent/tasks.txt, else tasks.json
//
//   CONCURRENCY=4         node swarm.mjs      # N parallel workers (default 3)
//   SWARM_ISOLATION=proc  node swarm.mjs      # default: in-process, isolated by cwd (fast)
//   SWARM_ISOLATION=vm    node swarm.mjs      # hardened: one ephemeral QEMU VM per worker
//
// Outputs: ~/myagent/swarm/results/*.json , ~/myagent/swarm/swarm.log , final summary.
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { spawn } from "node:child_process";

const HOME   = os.homedir();
const ROOT   = path.join(HOME, "myagent");
const SWARM  = path.join(ROOT, "swarm");
const RUNVM  = path.join(ROOT, "zvm777-sandbox.sh");
const ISO    = process.env.SWARM_ISOLATION || "proc";       // 'proc' | 'vm'
const CONC   = Math.max(1, parseInt(process.env.CONCURRENCY || "3", 10));
const ALLOWED = ["Read", "Glob", "Grep", "Bash", "Edit", "Write"];

// ── tiny formatting helpers (shared shape with agent-stream.mjs) ─────────────
const c   = (n, s) => `\x1b[${n}m${s}\x1b[0m`;
const dim = (s) => c(2, s);
const STATE = {
  idle:  c(90, "·idle "), init: c(35, "▶init "), think: c(37, "✎think"),
  tool:  c(36, "→tool "), done: c(32, "✓done "), err:   c(31, "✗err  "),
};

let totalCost = 0, doneCount = 0;
const results = [];

// ── task loading ─────────────────────────────────────────────────────────────
function loadTasks(argv) {
  const args = (argv || process.argv.slice(2)).filter((a) => !a.startsWith("-"));
  if (args.length) return args;
  const txt = path.join(ROOT, "tasks.txt");
  if (fs.existsSync(txt)) {
    return fs.readFileSync(txt, "utf8").split("\n")
      .map((l) => l.trim()).filter((l) => l && !l.startsWith("#"));
  }
  const json = path.join(ROOT, "tasks.json");
  if (fs.existsSync(json)) {
    const j = JSON.parse(fs.readFileSync(json, "utf8"));
    return Array.isArray(j) ? j : (j.tasks || []);
  }
  return ["List the files here and summarize what this project is."];
}

// ── live board: redraw a fixed (N+1)-row region in place ─────────────────────
class Board {
  constructor(rows) { this.rows = rows; this.printed = false; }
  render(header, lines) {
    if (this.printed) process.stdout.write(`\x1b[${this.rows + 1}A`);
    process.stdout.write([header, ...lines].map((l) => `\x1b[2K${l}`).join("\n") + "\n");
    this.printed = true;
  }
}
function draw(board, W, total) {
  const active = W.filter((w) => ["init", "think", "tool"].includes(w.state)).length;
  const header = `${c(1, "SWARM")} ${c(33, ISO)}  active=${active} done=${doneCount}/${total}  ${c(32, "$" + totalCost.toFixed(4))}`;
  const lines = W.map((w) => {
    const t = ((Date.now() - w.t0) / 1000).toFixed(1).padStart(5);
    const task = (w.task || "").replace(/\s+/g, " ").slice(0, 32).padEnd(32);
    return `${c(1, "W" + w.id)} ${STATE[w.state] || w.state} ${dim(task)} | t=${t}s tools=${String(w.tools).padStart(2)}`;
  });
  board.render(header, lines);
}

// ── result persistence ───────────────────────────────────────────────────────
function writeResult(i, w, task, retriesUsed) {
  const dir = path.join(SWARM, "results");
  fs.mkdirSync(dir, { recursive: true });
  const rec = {
    worker: i, task, ok: w.ok !== false, result: w.result || "",
    tools: w.tools || 0, elapsed_s: +(w.elapsed || 0).toFixed(2),
    cost_usd: +(w.cost || 0).toFixed(4), retries_used: retriesUsed || 0,
    error: w.err || null,
  };
  fs.writeFileSync(path.join(dir, `worker-${i}-${Date.now()}.json`), JSON.stringify(rec, null, 2));
  const retryTag = retriesUsed > 0 ? ` retries=${retriesUsed}` : "";
  fs.appendFileSync(path.join(SWARM, "swarm.log"),
    `${new Date().toISOString()} W${i} ${rec.ok ? "ok " : "ERR"} t=${rec.elapsed_s}s tools=${rec.tools} $${rec.cost_usd}${retryTag} :: ${task.slice(0, 60)}\n`);
}

// ── worker: in-process (proc) ────────────────────────────────────────────────
let _query;
async function runProc(i, task, w) {
  if (!_query) ({ query: _query } = await import("@anthropic-ai/claude-agent-sdk"));
  const cwd = path.join(SWARM, `worker-${i}`);
  fs.mkdirSync(cwd, { recursive: true });
  try {
    for await (const m of _query({ prompt: task, options: { cwd, allowedTools: ALLOWED, permissionMode: "acceptEdits" } })) {
      if (m.type === "system" && m.subtype === "init") w.state = "init";
      else if (m.type === "assistant") {
        for (const b of m.message.content) {
          if (b.type === "tool_use") { w.tools++; w.state = "tool"; }
          else if (b.type === "text" && b.text.trim()) w.state = "think";
        }
      } else if (m.type === "user") {
        w.state = "think"; // a tool_result came back
      } else if ("result" in m) {
        w.ok = true; w.result = m.result ?? ""; w.cost = m.total_cost_usd ?? 0;
      }
    }
    if (w.ok === null) w.ok = true;
  } catch (e) {
    w.state = "err"; w.ok = false; w.err = String(e?.message || e);
  }
}

// ── worker: VM-per-task (vm) — hardened, ephemeral ───────────────────────────
// Launches run-vm.sh with a 9p share. Requires the base image to run a guest-side
// worker that reads /mnt/io/task.txt and writes /mnt/io/result.json. Slow under TCG.
async function runVm(i, task, w) {
  const io = path.join(SWARM, `worker-${i}`, "io");
  fs.mkdirSync(io, { recursive: true });
  fs.writeFileSync(path.join(io, "task.txt"), task);
  fs.rmSync(path.join(io, "result.json"), { force: true });
  const img = process.env.VM_IMG || path.join(ROOT, "agent.qcow2");
  if (!fs.existsSync(img)) {
    w.state = "err"; w.ok = false;
    w.err = `base image not found: ${img} (build it once first — see build guide)`;
    return;
  }
  w.state = "tool";
  await new Promise((resolve) => {
    const p = spawn("bash", [RUNVM, img], { env: { ...process.env, VM_SHARE: io }, stdio: "ignore" });
    const poll = setInterval(() => {
      const rp = path.join(io, "result.json");
      if (fs.existsSync(rp)) {
        try {
          const r = JSON.parse(fs.readFileSync(rp, "utf8"));
          w.ok = !!r.ok; w.result = r.result || ""; w.cost = r.cost_usd || 0; w.tools = r.tools || 0;
        } catch (e) { w.ok = false; w.err = "bad result.json: " + e.message; }
        clearInterval(poll); try { p.kill(); } catch {} resolve();
      }
    }, 1000);
    p.on("exit", () => setTimeout(() => {
      if (w.ok === null) { w.ok = false; w.state = "err"; w.err = "vm exited without result"; }
      clearInterval(poll); resolve();
    }, 1500));
  });
}

// ── orchestrator ─────────────────────────────────────────────────────────────
async function main() {
  const argv = process.argv.slice(2);
  if (argv.includes("-h") || argv.includes("--help")) {
    console.log("swarm.mjs — N parallel agent workers over a task queue.\n" +
      "  CONCURRENCY=N  SWARM_ISOLATION=proc|vm  VM_IMG=path\n" +
      "  --retries N    retry each failed task up to N times (default 0)\n" +
      "  tasks: argv, else ~/myagent/tasks.txt, else tasks.json\n" +
      "  exit: 0=all ok  1=partial failure  2=all failed  3=fatal");
    return;
  }

  // parse --retries N; strip both flag and value before passing argv to loadTasks
  let RETRIES = 0;
  const ri = argv.indexOf("--retries");
  if (ri !== -1) {
    const rv = parseInt(argv[ri + 1], 10);
    RETRIES = (Number.isFinite(rv) && rv >= 0) ? rv : 0;
  }
  const taskArgv = argv.filter((a, idx) => a !== "--retries" && argv[idx - 1] !== "--retries");

  fs.mkdirSync(SWARM, { recursive: true });
  const tasks = loadTasks(taskArgv);
  const N = Math.min(CONC, tasks.length) || 1;
  const run = ISO === "vm" ? runVm : runProc;
  const W = Array.from({ length: N }, (_, i) =>
    ({ id: i, state: "idle", task: "", tools: 0, cost: 0, ok: null, t0: Date.now(), elapsed: 0 }));
  const board = new Board(N);

  let stopped = false;
  process.on("SIGINT", () => { stopped = true; });

  const ticker = setInterval(() => draw(board, W, tasks.length), 150);
  let qi = 0;
  async function worker(i) {
    const w = W[i];
    while (!stopped) {
      const idx = qi++;
      if (idx >= tasks.length) { w.state = "idle"; w.task = "(idle)"; break; }
      Object.assign(w, { state: "init", task: tasks[idx], tools: 0, cost: 0, ok: null, t0: Date.now() });
      let retriesUsed = 0;
      for (let attempt = 0; attempt <= RETRIES; attempt++) {
        if (attempt > 0) {
          totalCost += w.cost || 0;  // charge the failed attempt before reset
          Object.assign(w, { ok: null, err: undefined, tools: 0, cost: 0 });
          w.state = c(31, `↺retry ${attempt}/${RETRIES}`);
        }
        await run(i, tasks[idx], w);
        retriesUsed = attempt;
        if (w.ok !== false) break;
      }
      w.elapsed = (Date.now() - w.t0) / 1000;
      if (w.ok !== false) w.state = "done";
      totalCost += w.cost || 0; doneCount++;
      writeResult(i, w, tasks[idx], retriesUsed);
      results.push({ id: i, task: tasks[idx], ok: w.ok !== false, elapsed: w.elapsed, tools: w.tools, cost: w.cost || 0, retriesUsed });
    }
  }
  await Promise.all(W.map((_, i) => worker(i)));

  clearInterval(ticker);
  draw(board, W, tasks.length);
  console.log("\n" + c(1, "── swarm summary ──"));
  for (const r of results) {
    const tag = r.ok ? c(32, "✓") : c(31, "✗");
    const retry = r.retriesUsed > 0 ? c(33, ` retry=${r.retriesUsed}`) : "";
    console.log(`${tag} W${r.id} t=${r.elapsed.toFixed(1)}s tools=${r.tools} $${r.cost.toFixed(4)}${retry}  ${dim(r.task.slice(0, 50))}`);
  }
  const fail = results.filter((r) => !r.ok).length;
  console.log(`${c(1, "total")} tasks=${results.length} fail=${fail} ${c(32, "$" + totalCost.toFixed(4))}  results -> ${SWARM}/results`);
  // exit code: 0 = all ok, 1 = partial failure, 2 = all workers failed, 3 = fatal
  // orchestrator error (thrown out of main, handled below — kept distinct from 2).
  process.exit(fail === 0 ? 0 : fail === results.length ? 2 : 1);
}

main().catch((e) => { console.error(c(31, "swarm fatal: ") + (e?.stack || e)); process.exit(3); });
