// agent-stream.mjs — Agent SDK with readable, real-time progress instead of raw dumps.
// Prints a timestamped line per event: thinking text, each tool call, each result,
// a live spinner while the agent works, and a final summary with cost.
//   node agent-stream.mjs "your task here"
import { query } from "@anthropic-ai/claude-agent-sdk";

const task = process.argv.slice(2).join(" ") ||
  "What files are in this directory? Summarize what this project is.";

const t0 = Date.now();
const ts = () => ((Date.now() - t0) / 1000).toFixed(1).padStart(5) + "s";
const dim = (s) => `\x1b[2m${s}\x1b[0m`;
const c = (n, s) => `\x1b[${n}m${s}\x1b[0m`;

// lightweight spinner shown between events so it always feels "live"
const frames = ["⠋","⠙","⠹","⠸","⠼","⠴","⠦","⠧","⠇","⠏"];
let fi = 0, spin = setInterval(() => {
  process.stdout.write(`\r${dim(ts())} ${c(36, frames[fi++ % frames.length])} working…   `);
}, 80);
const line = (s) => { process.stdout.write("\r\x1b[K"); console.log(s); };

let tools = 0;
try {
  for await (const m of query({
    prompt: task,
    options: { allowedTools: ["Read", "Glob", "Grep", "Bash"], permissionMode: "acceptEdits" },
  })) {
    if (m.type === "system" && m.subtype === "init") {
      line(`${dim(ts())} ${c(35, "▶ session")} ${dim(m.session_id ?? "")}`);
    } else if (m.type === "assistant") {
      for (const b of m.message.content) {
        if (b.type === "text" && b.text.trim()) {
          line(`${dim(ts())} ${c(37, "✎")} ${b.text.trim()}`);
        } else if (b.type === "tool_use") {
          tools++;
          const arg = JSON.stringify(b.input);
          line(`${dim(ts())} ${c(36, "→ " + b.name)} ${dim(arg.length > 80 ? arg.slice(0, 80) + "…" : arg)}`);
        }
      }
    } else if (m.type === "user") {
      for (const b of m.message?.content ?? []) {
        if (b.type === "tool_result") {
          const out = typeof b.content === "string"
            ? b.content
            : (b.content ?? []).map((x) => x.text ?? "").join("");
          const first = (out || "").split("\n")[0].slice(0, 80);
          line(`${dim(ts())} ${c(b.is_error ? 31 : 32, b.is_error ? "✗" : "✓")} ${dim(first)}`);
        }
      }
    } else if ("result" in m) {
      clearInterval(spin);
      line("");
      line(`${c(32, "● done")}  ${ts().trim()} elapsed · ${tools} tool calls · $${(m.total_cost_usd ?? 0).toFixed(4)}`);
      line(m.result ?? "");
    }
  }
} finally {
  clearInterval(spin);
  process.stdout.write("\r\x1b[K");
}
