// Wave manifest. The *only* contract between wf and the main-loop agent:
// a JSON file listing which agents to spawn, with each agent's prompt, label,
// optional schema, and the exact file path where its result goes.

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

use crate::plan::{AgentSpec, Plan, SchemaSpec};
use crate::state::{NextSlot, State, WaveKind};
use crate::template;

#[derive(Debug, Serialize, Deserialize)]
pub struct Manifest {
    pub run_id: String,
    pub wave: u32,
    pub phase: String,
    pub kind: WaveKind,
    /// Human-facing hint on what the main-loop agent should do with this
    /// wave's results before re-running `wf advance`.
    pub next_action: String,
    pub agents: Vec<ManifestAgent>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ManifestAgent {
    pub id: String,
    pub label: String,
    pub prompt: String,
    /// Where the main-loop agent should write this agent's result. Relative
    /// to the run directory. Reader must create any parent directories.
    pub result_file: String,
    /// Required top-level keys on the result JSON, if the agent is schema'd.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub required_keys: Vec<String>,
    /// Anchor back to what produced the finding this verifier is checking
    /// (verify waves only).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub finding_ref: Option<FindingAnchor>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct FindingAnchor {
    pub source_phase: String,
    pub source_agent: String,
    pub finding_id: String,
    pub lens: String,
}

impl Manifest {
    pub fn for_slot(plan: &Plan, slot: &NextSlot, wave: u32, state: &State) -> Result<Self> {
        match slot {
            NextSlot::Plan { phase_idx } => Ok(plan_manifest(plan, *phase_idx, wave, state)),
            NextSlot::Verify => {
                let pending = state
                    .verify_pending
                    .as_ref()
                    .expect("Verify slot implies verify_pending is Some");
                Ok(verify_manifest(plan, wave, pending, state))
            }
            NextSlot::Discovery { phase_idx, round } => {
                Ok(discovery_manifest(plan, *phase_idx, *round, wave, state))
            }
            NextSlot::Critic => Ok(critic_manifest(plan, wave, state)),
        }
    }

    pub fn write(&self, run_dir: &Path) -> Result<()> {
        let dir = run_dir.join(format!("wave-{:03}", self.wave));
        fs::create_dir_all(dir.join("results"))
            .with_context(|| format!("creating {}", dir.display()))?;
        let p = dir.join("manifest.json");
        fs::write(&p, serde_json::to_string_pretty(self)?)
            .with_context(|| format!("writing {}", p.display()))?;
        Ok(())
    }

    pub fn read(run_dir: &Path, wave: u32) -> Result<Self> {
        let p = run_dir
            .join(format!("wave-{:03}", wave))
            .join("manifest.json");
        let text = fs::read_to_string(&p).with_context(|| format!("reading {}", p.display()))?;
        serde_json::from_str(&text).with_context(|| format!("parsing {}", p.display()))
    }
}

fn plan_manifest(plan: &Plan, phase_idx: usize, wave: u32, state: &State) -> Manifest {
    let phase = &plan.phases[phase_idx];
    let agents = phase
        .agents
        .iter()
        .enumerate()
        .map(|(n, a)| make_plan_agent(plan, phase, a, wave, n, None))
        .collect();
    Manifest {
        run_id: state.run_id.clone(),
        wave,
        phase: phase.name.clone(),
        kind: WaveKind::Plan,
        next_action: format!(
            "Spawn all {} agents in parallel (one assistant message with multiple Agent \
             tool_use blocks). For each agent, invoke the Agent tool with the given prompt, \
             collect its final reply, and write the JSON to the given result_file path (make \
             it a valid JSON object; `{{\"text\": \"...\"}}` is fine for unschematised \
             agents). Then run `wf advance` on the same run directory.",
            phase.agents.len()
        ),
        agents,
    }
}

fn discovery_manifest(
    plan: &Plan,
    phase_idx: usize,
    round: u32,
    wave: u32,
    state: &State,
) -> Manifest {
    let phase = &plan.phases[phase_idx];
    let seen_count = state.seen_findings.len();
    let agents: Vec<ManifestAgent> = phase
        .agents
        .iter()
        .enumerate()
        .map(|(n, a)| {
            let mut agent = make_plan_agent(plan, phase, a, wave, n, Some(round));
            agent.prompt = template::discovery_nudge(&a.prompt, round, seen_count);
            agent
        })
        .collect();
    Manifest {
        run_id: state.run_id.clone(),
        wave,
        phase: format!("Discovery ({} round {})", phase.name, round),
        kind: WaveKind::Discovery,
        next_action: format!(
            "Spawn all {} discovery agents in parallel. They re-run the original phase prompts \
             with a nudge telling them to find NEW items only. New items trigger a verify wave; \
             an empty round counts toward the dry streak (plan sets how many consecutive empties \
             end the loop). Then run `wf advance`.",
            phase.agents.len()
        ),
        agents,
    }
}

fn verify_manifest(
    plan: &Plan,
    wave: u32,
    pending: &crate::state::VerifyPending,
    state: &State,
) -> Manifest {
    let mut agents = Vec::new();
    for item in &pending.items {
        for lens in &plan.rules.lenses {
            let id = format!("{}--{}", item.finding_id, lens);
            let prompt = template::verify_prompt(&pending.source_phase, item, lens);
            agents.push(ManifestAgent {
                id: id.clone(),
                label: format!("verify:{id}"),
                prompt,
                result_file: result_path(wave, agents.len(), &id),
                required_keys: vec![
                    "confirmed".to_string(),
                    "observed".to_string(),
                    "reasoning".to_string(),
                    "severity".to_string(),
                ],
                finding_ref: Some(FindingAnchor {
                    source_phase: pending.source_phase.clone(),
                    source_agent: item.source_agent.clone(),
                    finding_id: item.finding_id.clone(),
                    lens: lens.clone(),
                }),
            });
        }
    }
    Manifest {
        run_id: state.run_id.clone(),
        wave,
        phase: format!("Verify ({})", pending.source_phase),
        kind: WaveKind::Verify,
        next_action: format!(
            "Spawn all {} verifier agents in parallel. Each must return a JSON object with keys \
             `confirmed` (bool), `observed` (string), `reasoning` (string), `severity` \
             (\"none\"|\"low\"|\"medium\"|\"high\"). Then run `wf advance`.",
            agents.len()
        ),
        agents,
    }
}

fn critic_manifest(plan: &Plan, wave: u32, state: &State) -> Manifest {
    let prompt = template::critic_prompt(&plan.name, state);
    Manifest {
        run_id: state.run_id.clone(),
        wave,
        phase: "Critic".to_string(),
        kind: WaveKind::Critic,
        next_action:
            "Spawn one agent with the given prompt. Return a JSON object with a `gaps` array of \
             strings — one gap per sentence. Then run `wf advance`."
                .to_string(),
        agents: vec![ManifestAgent {
            id: "critic".to_string(),
            label: "critic".to_string(),
            prompt,
            result_file: result_path(wave, 0, "critic"),
            required_keys: vec!["gaps".to_string()],
            finding_ref: None,
        }],
    }
}

/// Common builder for both plan waves and discovery waves. `round` is `None`
/// for a plan wave (first pass) and `Some(n)` for a discovery round — in the
/// second case the agent id gets a `--dN` suffix so the result files don't
/// collide across rounds.
fn make_plan_agent(
    plan: &Plan,
    phase: &crate::plan::Phase,
    a: &AgentSpec,
    wave: u32,
    index: usize,
    round: Option<u32>,
) -> ManifestAgent {
    let id = match round {
        Some(r) => format!("{}--d{}", a.id, r),
        None => a.id.clone(),
    };
    ManifestAgent {
        id: id.clone(),
        label: a
            .label
            .clone()
            .unwrap_or_else(|| match round {
                Some(r) => format!("{}:{}:d{}", phase.name, a.id, r),
                None => format!("{}:{}", phase.name, a.id),
            }),
        prompt: a.prompt.clone(),
        result_file: result_path(wave, index, &id),
        required_keys: schema_required(plan, a),
        finding_ref: None,
    }
}

fn schema_required(plan: &Plan, a: &AgentSpec) -> Vec<String> {
    a.schema
        .as_ref()
        .and_then(|s| plan.schemas.get(s))
        .map(|s: &SchemaSpec| s.required.clone())
        .unwrap_or_default()
}

/// The agent's position in the wave keeps files apart when two ids sanitize to
/// the same text, or differ only by case on a case-insensitive filesystem.
fn result_path(wave: u32, index: usize, agent_id: &str) -> String {
    format!("wave-{:03}/results/{:02}-{}.json", wave, index, sanitize(agent_id))
}

fn sanitize(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '-' })
        .collect()
}
