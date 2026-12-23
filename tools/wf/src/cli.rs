// CLI surface and subcommand implementations. Each subcommand prints a
// progress line summarizing what it did, then exits 0; a non-zero exit means
// the next step can't proceed from current state.

use anyhow::{bail, Context, Result};
use clap::{Parser, Subcommand};
use std::fs;
use std::path::{Path, PathBuf};

use crate::advance;
use crate::manifest::Manifest;
use crate::plan::Plan;
use crate::state::State;

#[derive(Parser, Debug)]
#[command(
    name = "wf",
    version,
    about = "Local workflow orchestrator and ultracode harness.",
    long_about = "Reads a plan.toml, emits a manifest the main-loop agent spawns agents against, \
advances phase-by-phase from results on disk. With ultracode=true in the plan, verify waves and a \
completeness critic are inserted automatically; set `[rules].discovery_rounds > 0` to enable \
loop-until-dry re-discovery after each plan phase."
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand, Debug)]
pub enum Command {
    /// Validate a plan and emit the first wave's manifest.
    Plan {
        /// Path to the plan.toml file.
        plan_file: PathBuf,
        /// Run directory. Created if it doesn't exist.
        run_dir: PathBuf,
    },
    /// Consume the current wave's results and emit the next wave (or finalize).
    Advance {
        /// Run directory, as passed to `plan`.
        run_dir: PathBuf,
    },
    /// Print the run's current state without changing anything.
    Status { run_dir: PathBuf },
    /// Write a final markdown report from the state ledger and all results.
    Report {
        run_dir: PathBuf,
        /// Output path. Defaults to <run_dir>/report.md.
        #[arg(long)]
        output: Option<PathBuf>,
    },
}

pub fn plan_cmd(plan_file: &Path, run_dir: &Path) -> Result<()> {
    let plan_text = fs::read_to_string(plan_file)
        .with_context(|| format!("reading plan file {}", plan_file.display()))?;
    let plan: Plan = toml::from_str(&plan_text)
        .with_context(|| format!("parsing plan file {}", plan_file.display()))?;
    plan.validate()?;

    if run_dir.exists() {
        let state_path = run_dir.join("state.json");
        if state_path.exists() {
            bail!(
                "run directory {} already has state.json; pass a new directory, or delete this one",
                run_dir.display()
            );
        }
    } else {
        fs::create_dir_all(run_dir)
            .with_context(|| format!("creating run dir {}", run_dir.display()))?;
    }
    fs::write(run_dir.join("plan.toml"), plan_text)?;

    let mut state = State::new(&plan);
    let slot = state.next_slot(&plan)?.expect(
        "a validated plan has at least one non-empty phase, so the first slot must be Some",
    );
    let manifest = Manifest::for_slot(&plan, &slot, 0, &state)?;
    state.record_manifest(&manifest);
    state.write(run_dir)?;
    manifest.write(run_dir)?;

    println!(
        "wf plan: run {} phase {} ({} agent{}) — manifest at {}",
        state.run_id,
        manifest.phase,
        manifest.agents.len(),
        if manifest.agents.len() == 1 { "" } else { "s" },
        run_dir
            .join(format!("wave-{:03}", manifest.wave))
            .join("manifest.json")
            .display()
    );
    Ok(())
}

pub fn advance_cmd(run_dir: &Path) -> Result<()> {
    advance::advance(run_dir)
}

pub fn status_cmd(run_dir: &Path) -> Result<()> {
    let state = State::read(run_dir)?;
    let plan_text = fs::read_to_string(run_dir.join("plan.toml"))?;
    let plan: Plan = toml::from_str(&plan_text)?;
    println!("run_id:     {}", state.run_id);
    println!(
        "plan:       {}  (ultracode={})",
        plan.name, plan.ultracode
    );
    println!(
        "position:   phase_idx={} / {}, wave_counter={}, verify_pending={}, discovery={}",
        state.current_phase,
        plan.phases.len(),
        state.current_wave,
        state.verify_pending.is_some(),
        state
            .discovery
            .as_ref()
            .map(|d| format!("phase {} round {} dry {}", d.phase_idx, d.round, d.dry))
            .unwrap_or_else(|| "none".to_string())
    );
    println!("seen_findings: {}", state.seen_findings.len());
    println!("history:");
    for w in &state.history {
        println!(
            "  wave {:03} phase={:<36} kind={:<9} agents={:>3} results={:>3} findings={:>3} new={:>3} confirmed={:>3} refuted={:>3}",
            w.wave,
            w.phase,
            format!("{:?}", w.kind).to_ascii_lowercase(),
            w.agents_requested,
            w.results_recorded,
            w.findings_count,
            w.new_findings,
            w.verified_confirmed,
            w.verified_refuted
        );
    }
    Ok(())
}

pub fn report_cmd(run_dir: &Path, output: Option<&Path>) -> Result<()> {
    let out = output
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| run_dir.join("report.md"));
    advance::render_report(run_dir, &out)?;
    println!("report: {}", out.display());
    Ok(())
}
