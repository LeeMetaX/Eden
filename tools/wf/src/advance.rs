// Wave advance: read every result the main-loop agent wrote for the current
// wave, validate it against the manifest's required keys, record a WaveRecord,
// then compute the next wave (plan / verify / discovery / critic) or finalize.
//
// This is where the ultracode policy lives: a plan or discovery wave with
// findings inserts a verify before anything else; after that verify, if
// discovery is configured and this plan phase hasn't started its loop yet, we
// enter discovery mode and keep looping until the dry streak hits the
// configured cap OR discovery_rounds is exhausted.

use anyhow::{Context, Result};
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use crate::manifest::Manifest;
use crate::plan::Plan;
use crate::schema;
use crate::signature::signature;
use crate::state::{DiscoveryCtx, FindingRef, State, VerifyPending, WaveKind, WaveRecord};
use crate::verify;

pub fn advance(run_dir: &Path) -> Result<()> {
    let mut state = State::read(run_dir)?;
    let plan_text = fs::read_to_string(run_dir.join("plan.toml"))
        .context("reading plan.toml from run dir")?;
    let plan: Plan = toml::from_str(&plan_text).context("parsing plan.toml from run dir")?;

    let manifest = Manifest::read(run_dir, state.current_wave)?;

    let outcome = read_results(run_dir, &plan, &manifest, &state.seen_findings)?;

    let rec = WaveRecord {
        wave: manifest.wave,
        phase: manifest.phase.clone(),
        kind: manifest.kind,
        agents_requested: manifest.agents.len(),
        results_recorded: outcome.recorded,
        findings_count: outcome.findings.len(),
        new_findings: outcome.new_findings.len(),
        verified_confirmed: outcome.confirmed,
        verified_refuted: outcome.refuted,
    };
    state.record_wave_result(rec);

    // Fold the wave's effect into state. Each branch is explicit so the state
    // machine is auditable from this one function.
    match manifest.kind {
        WaveKind::Plan => {
            // Record the phase just consumed.
            let phase_idx = state.current_phase;
            state.current_phase += 1;

            // Seed seen_findings with everything this first wave produced.
            // `new_findings` on a plan wave is equal to `findings_count` because
            // seen was empty for this phase, but we still gate on signature to
            // keep the invariant that only new findings go into verify.
            let fresh = outcome.new_findings.clone();
            for f in &fresh {
                state.seen_findings.insert(signature(&f.item_json));
            }

            // Queue verify over the fresh findings.
            if state.ultracode && !fresh.is_empty() {
                state.verify_pending = Some(VerifyPending {
                    source_phase: manifest.phase.clone(),
                    items: fresh,
                });
            }

            // Start a discovery context for this phase if ultracode asked
            // for rounds > 0. Discovery runs after the verify wave (if any)
            // via `next_slot`'s priority order.
            if state.ultracode && plan.rules.discovery_rounds > 0 {
                state.discovery = Some(DiscoveryCtx {
                    phase_idx,
                    round: 0,
                    dry: 0,
                });
            }
        }

        WaveKind::Verify => {
            // Always clear the pending verify. No state-machine cycles hinge
            // on whether the source was a plan wave vs a discovery wave;
            // discovery (if any) was already set up at the plan wave's advance.
            state.verify_pending = None;
        }

        WaveKind::Discovery => {
            let d = state
                .discovery
                .as_mut()
                .expect("Discovery wave must be paired with state.discovery = Some");
            d.round += 1;

            if outcome.new_findings.is_empty() {
                d.dry += 1;
            } else {
                d.dry = 0;
                for f in &outcome.new_findings {
                    state.seen_findings.insert(signature(&f.item_json));
                }
                state.verify_pending = Some(VerifyPending {
                    source_phase: manifest.phase.clone(),
                    items: outcome.new_findings.clone(),
                });
            }

            // End-of-loop conditions. `dry_streak` default is 2 (empty, empty).
            // `discovery_rounds` is the hard cap.
            let hit_cap = d.round >= plan.rules.discovery_rounds;
            let hit_dry = d.dry >= plan.rules.dry_streak;
            if hit_cap || hit_dry {
                state.discovery = None;
            }
        }

        WaveKind::Critic => {
            state.critic_pending = false;
        }
    }

    let next_slot = state.next_slot(&plan)?;
    state.current_wave += 1;
    match next_slot {
        None => {
            state.write(run_dir)?;
            println!(
                "wf advance: wave {:03} ({}) done — plan finished. {} wave{} in history. Run \
                 `wf report` to render.",
                manifest.wave,
                manifest.phase,
                state.history.len(),
                if state.history.len() == 1 { "" } else { "s" }
            );
        }
        Some(slot) => {
            let next = Manifest::for_slot(&plan, &slot, state.current_wave, &state)?;
            next.write(run_dir)?;
            state.record_manifest(&next);
            state.write(run_dir)?;
            println!(
                "wf advance: wave {:03} ({}) done — findings={} new={} confirmed={} refuted={}. \
                 Next wave {:03} ({}) manifest at {}.",
                manifest.wave,
                manifest.phase,
                outcome.findings.len(),
                outcome.new_findings.len(),
                outcome.confirmed,
                outcome.refuted,
                next.wave,
                next.phase,
                run_dir
                    .join(format!("wave-{:03}", next.wave))
                    .join("manifest.json")
                    .display()
            );
        }
    }
    Ok(())
}

struct WaveOutcome {
    recorded: usize,
    findings: Vec<FindingRef>,
    new_findings: Vec<FindingRef>,
    confirmed: usize,
    refuted: usize,
}

fn read_results(
    run_dir: &Path,
    plan: &Plan,
    manifest: &Manifest,
    seen: &BTreeSet<String>,
) -> Result<WaveOutcome> {
    let mut findings = Vec::new();
    let mut new_findings = Vec::new();
    let mut confirmed = 0usize;
    let mut refuted = 0usize;
    let mut recorded = 0usize;
    let mut errors = Vec::<String>::new();

    for a in &manifest.agents {
        let p = run_dir.join(&a.result_file);
        let text = match fs::read_to_string(&p) {
            Ok(t) => t,
            Err(_) => {
                errors.push(format!(
                    "missing result file for agent {}: {}",
                    a.id,
                    p.display()
                ));
                continue;
            }
        };
        let value: serde_json::Value = match serde_json::from_str(&text) {
            Ok(v) => v,
            Err(e) => {
                errors.push(format!("agent {}: not valid JSON ({e})", a.id));
                continue;
            }
        };
        if !a.required_keys.is_empty() {
            if let Err(e) = schema::check_required_keys(&value, &a.required_keys) {
                errors.push(format!("agent {}: {}", a.id, e));
                continue;
            }
        }
        recorded += 1;

        match manifest.kind {
            WaveKind::Plan | WaveKind::Discovery => {
                for (idx, item) in plan.findings_in(&value).iter().enumerate() {
                    if !verify::is_finding(item) {
                        continue;
                    }
                    let fid = format!("{}:{}", a.id, idx);
                    let finding = FindingRef {
                        finding_id: fid,
                        source_agent: a.id.clone(),
                        item_json: item.clone(),
                    };
                    findings.push(finding.clone());
                    if !seen.contains(&signature(&finding.item_json)) {
                        new_findings.push(finding);
                    }
                }
            }
            WaveKind::Verify => {
                if value
                    .get("confirmed")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false)
                {
                    confirmed += 1;
                } else {
                    refuted += 1;
                }
            }
            WaveKind::Critic => {}
        }
    }
    if !errors.is_empty() {
        eprintln!("wf advance: {} result issue(s):", errors.len());
        for e in errors.iter().take(10) {
            eprintln!("  - {e}");
        }
        if errors.len() > 10 {
            eprintln!("  (and {} more)", errors.len() - 10);
        }
    }
    Ok(WaveOutcome {
        recorded,
        findings,
        new_findings,
        confirmed,
        refuted,
    })
}

/// Walk every wave on disk, pull every result file, and emit a markdown report.
pub fn render_report(run_dir: &Path, output: &Path) -> Result<()> {
    let state = State::read(run_dir)?;
    let mut md = String::new();
    md.push_str(&format!("# wf report: {}\n\n", state.plan_name));
    md.push_str(&format!(
        "- run id: `{}`\n- ultracode: {}\n- waves: {}\n- distinct findings seen: {}\n\n",
        state.run_id,
        state.ultracode,
        state.history.len(),
        state.seen_findings.len()
    ));

    md.push_str("## Wave ledger\n\n");
    md.push_str(
        "| Wave | Phase | Kind | Agents | Results | Findings | New | Confirmed | Refuted |\n",
    );
    md.push_str("|---:|---|---|---:|---:|---:|---:|---:|---:|\n");
    for w in &state.history {
        md.push_str(&format!(
            "| {:03} | {} | {} | {} | {} | {} | {} | {} | {} |\n",
            w.wave,
            w.phase,
            match w.kind {
                WaveKind::Plan => "plan",
                WaveKind::Verify => "verify",
                WaveKind::Discovery => "discovery",
                WaveKind::Critic => "critic",
            },
            w.agents_requested,
            w.results_recorded,
            w.findings_count,
            w.new_findings,
            w.verified_confirmed,
            w.verified_refuted,
        ));
    }
    md.push('\n');

    for w in &state.history {
        md.push_str(&format!("## Wave {:03} — {}\n\n", w.wave, w.phase));
        let manifest = Manifest::read(run_dir, w.wave).ok();
        let manifest = match manifest {
            Some(m) => m,
            None => {
                md.push_str("_(manifest for this wave is missing on disk)_\n\n");
                continue;
            }
        };
        let results_dir = manifest.results_dir(run_dir);
        for a in &manifest.agents {
            md.push_str(&format!("### `{}`\n\n", a.id));
            let p = results_dir.join(format!("{}.json", sanitize(&a.id)));
            match fs::read_to_string(&p) {
                Ok(text) => {
                    md.push_str("```json\n");
                    md.push_str(text.trim_end());
                    md.push_str("\n```\n\n");
                }
                Err(_) => {
                    md.push_str("_(no result on disk for this agent)_\n\n");
                }
            }
        }
    }

    fs::write(output, md).with_context(|| format!("writing {}", output.display()))?;
    Ok(())
}

fn sanitize(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '-' })
        .collect()
}
