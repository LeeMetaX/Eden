// Run state ledger. One JSON file at <run_dir>/state.json tracks where the
// run is: which plan phase is current, whether an ultracode verify is pending,
// whether we're inside a discovery loop, the wave counter, and a compact
// history of every wave.

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use crate::manifest::Manifest;
use crate::plan::Plan;

#[derive(Debug, Serialize, Deserialize)]
pub struct State {
    pub run_id: String,
    pub plan_name: String,
    pub ultracode: bool,
    /// Index into `plan.phases`. When past the end, only discovery / verify /
    /// critic inserts remain.
    pub current_phase: usize,
    /// Monotonic wave counter. Each call to `advance` writes a new wave.
    pub current_wave: u32,
    /// If Some, the next slot is a verify over these findings instead of the
    /// next plan or discovery wave. Consumed by the next manifest.
    pub verify_pending: Option<VerifyPending>,
    /// If Some, we're inside a discovery loop for a particular plan phase.
    pub discovery: Option<DiscoveryCtx>,
    /// If true, the critic wave still needs to run after the explicit phases
    /// and any pending verify / discovery.
    pub critic_pending: bool,
    /// Signatures of every finding ever recorded during this run — used to
    /// dedup discovery-wave results against prior waves.
    pub seen_findings: BTreeSet<String>,
    pub history: Vec<WaveRecord>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct VerifyPending {
    /// The phase name those findings came from — carried through to the
    /// verify manifest for reporting.
    pub source_phase: String,
    pub items: Vec<FindingRef>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct DiscoveryCtx {
    /// Which `plan.phases` entry is being looped.
    pub phase_idx: usize,
    /// How many discovery rounds have been issued so far (0 = not yet
    /// issued any).
    pub round: u32,
    /// Consecutive discovery rounds that produced no new findings.
    pub dry: u32,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct FindingRef {
    /// Where the finding came from: `<agent_id>:<index-in-array>`.
    pub finding_id: String,
    pub source_agent: String,
    pub item_json: serde_json::Value,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct WaveRecord {
    pub wave: u32,
    pub phase: String,
    pub kind: WaveKind,
    pub agents_requested: usize,
    pub results_recorded: usize,
    /// Count of items the plan's findings path pointed at where
    /// `item.result == "finding"`. For a discovery wave this is the raw count
    /// before dedup; `new_findings` is after dedup against `seen_findings`.
    pub findings_count: usize,
    /// For plan and discovery waves: how many findings were new (not already
    /// in `seen_findings`). Always equal to `findings_count` on the first
    /// plan wave for a phase.
    pub new_findings: usize,
    pub verified_confirmed: usize,
    pub verified_refuted: usize,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WaveKind {
    Plan,
    Verify,
    Discovery,
    Critic,
}

/// What the next manifest should be. Returned by `State::next_slot`.
#[derive(Debug, Clone)]
pub enum NextSlot {
    Plan { phase_idx: usize },
    Verify,
    Discovery { phase_idx: usize, round: u32 },
    Critic,
}

impl State {
    pub fn new(plan: &Plan) -> Self {
        let ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let slug: String = plan
            .name
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' })
            .collect();
        State {
            run_id: format!("{slug}-{ts}"),
            plan_name: plan.name.clone(),
            ultracode: plan.ultracode,
            current_phase: 0,
            current_wave: 0,
            verify_pending: None,
            discovery: None,
            critic_pending: plan.ultracode && plan.rules.critic,
            seen_findings: BTreeSet::new(),
            history: vec![],
        }
    }

    pub fn read(run_dir: &Path) -> Result<Self> {
        let p = run_dir.join("state.json");
        let text = fs::read_to_string(&p)
            .with_context(|| format!("reading {}; has `wf plan` been run?", p.display()))?;
        serde_json::from_str(&text).with_context(|| format!("parsing {}", p.display()))
    }

    pub fn write(&self, run_dir: &Path) -> Result<()> {
        let p = run_dir.join("state.json");
        let text = serde_json::to_string_pretty(self)?;
        fs::write(&p, text).with_context(|| format!("writing {}", p.display()))
    }

    /// Decide which kind of wave comes next.
    ///
    /// Priority:
    /// 1. A pending verify always runs next — ultracode's verify-before-
    ///    anything-else rule.
    /// 2. An active discovery context runs its next round.
    /// 3. Otherwise, the next plan phase, if any remain.
    /// 4. Otherwise, the critic, if ultracode asked for one and it hasn't run.
    pub fn next_slot(&self, plan: &Plan) -> Result<Option<NextSlot>> {
        if self.verify_pending.is_some() {
            return Ok(Some(NextSlot::Verify));
        }
        if let Some(d) = &self.discovery {
            // The round number to emit next is round + 1 — this field counts
            // completed rounds, and we're deciding the upcoming one.
            return Ok(Some(NextSlot::Discovery {
                phase_idx: d.phase_idx,
                round: d.round + 1,
            }));
        }
        if self.current_phase < plan.phases.len() {
            return Ok(Some(NextSlot::Plan {
                phase_idx: self.current_phase,
            }));
        }
        if self.critic_pending {
            return Ok(Some(NextSlot::Critic));
        }
        Ok(None)
    }

    pub fn record_manifest(&mut self, manifest: &Manifest) {
        self.current_wave = manifest.wave;
    }

    pub fn record_wave_result(&mut self, rec: WaveRecord) {
        self.history.push(rec);
    }
}
