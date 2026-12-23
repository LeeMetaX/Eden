// Wave advance: read every result the main-loop agent wrote for the current
// wave, validate it against the manifest's required keys, record a WaveRecord,
// then compute the next wave (plan / verify / discovery / critic) or finalize.
//
// This is where the ultracode policy lives: a plan or discovery wave with
// findings inserts a verify before anything else; after that verify, if
// discovery is configured and this plan phase hasn't started its loop yet, we
// enter discovery mode and keep looping until the dry streak hits the
// configured cap OR discovery_rounds is exhausted.

use anyhow::{bail, Context, Result};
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
    let mut seen = seen.clone();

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
                    if seen.insert(signature(&finding.item_json)) {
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
    // Moving on would record the wave as done: a lost verifier would clear
    // its finding and a lost discovery result would count as a dry round.
    if !errors.is_empty() {
        bail!(
            "wave {:03} not advanced, {} result issue(s); fix them and run `wf advance` again:\n  - {}",
            manifest.wave,
            errors.len(),
            errors.join("\n  - ")
        );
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
        for a in &manifest.agents {
            md.push_str(&format!("### `{}`\n\n", a.id));
            match fs::read_to_string(run_dir.join(&a.result_file)) {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::plan_cmd;
    use serde_json::json;
    use std::path::PathBuf;

    /// Start a run of `plan` in a fresh directory.
    fn start(name: &str, plan: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("wf-test-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let plan_file = root.join("in.toml");
        fs::write(&plan_file, plan).unwrap();
        let run = root.join("run");
        plan_cmd(&plan_file, &run).unwrap();
        run
    }

    fn put(run: &Path, wave: u32, agent: &str, value: serde_json::Value) {
        let m = Manifest::read(run, wave).unwrap();
        let a = m.agents.iter().find(|a| a.id == agent).unwrap();
        fs::write(run.join(&a.result_file), value.to_string()).unwrap();
    }

    fn finding(id: &str) -> serde_json::Value {
        json!({"checks": [{"id": id, "result": "finding"}]})
    }

    const TWO_AGENTS: &str = r#"
name = "t"
ultracode = true
[[phases]]
name = "Survey"
[[phases.agents]]
id = "check.a"
prompt = "p"
schema = "checks"
[[phases.agents]]
id = "check-a"
prompt = "p"
schema = "checks"
[schemas.checks]
required = ["checks"]
"#;

    #[test]
    fn plan_without_rules_table_still_verifies_and_runs_the_critic() {
        let run = start("rules", TWO_AGENTS);
        put(&run, 0, "check.a", finding("x"));
        put(&run, 0, "check-a", json!({"checks": []}));
        advance(&run).unwrap();
        let m = Manifest::read(&run, 1).unwrap();
        assert_eq!(m.kind, WaveKind::Verify);
        let lenses: Vec<_> = m.agents.iter().map(|a| a.finding_ref.as_ref().unwrap().lens.as_str()).collect();
        assert_eq!(lenses, ["reproduce", "refute"]);
        assert!(State::read(&run).unwrap().critic_pending);
    }

    #[test]
    fn incomplete_or_invalid_results_do_not_advance() {
        let run = start("incomplete", TWO_AGENTS);
        let before = fs::read_to_string(run.join("state.json")).unwrap();
        put(&run, 0, "check.a", finding("x"));
        let second = run.join(&Manifest::read(&run, 0).unwrap().agents[1].result_file);
        for bad in [None, Some("not json"), Some("{\"other\": 1}")] {
            match bad {
                None => drop(fs::remove_file(&second)),
                Some(text) => fs::write(&second, text).unwrap(),
            }
            let err = advance(&run).unwrap_err().to_string();
            assert!(err.contains("check-a"), "{bad:?}: {err}");
            assert_eq!(fs::read_to_string(run.join("state.json")).unwrap(), before, "{bad:?}");
            assert!(!run.join("wave-001").exists(), "{bad:?}");
        }
        put(&run, 0, "check-a", json!({"checks": []}));
        advance(&run).unwrap();
        assert_eq!(State::read(&run).unwrap().current_wave, 1);
    }

    #[test]
    fn same_finding_from_two_agents_in_one_wave_counts_once() {
        let run = start("dedup", TWO_AGENTS);
        put(&run, 0, "check.a", json!({"checks": [{"id": "x", "result": "finding"}]}));
        put(&run, 0, "check-a", json!({"checks": [{"result": "finding", "id": "x"}]}));
        advance(&run).unwrap();
        let rec = &State::read(&run).unwrap().history[0];
        assert_eq!((rec.findings_count, rec.new_findings), (2, 1));
        assert_eq!(Manifest::read(&run, 1).unwrap().agents.len(), 2);
    }

    #[test]
    fn agents_with_similar_ids_keep_separate_results_in_the_report() {
        let run = start("paths", TWO_AGENTS);
        put(&run, 0, "check.a", finding("from-dot"));
        put(&run, 0, "check-a", finding("from-dash"));
        advance(&run).unwrap();
        assert_eq!(State::read(&run).unwrap().history[0].new_findings, 2);
        let m = Manifest::read(&run, 1).unwrap();
        let files: BTreeSet<_> = m.agents.iter().map(|a| a.result_file.to_lowercase()).collect();
        assert_eq!(files.len(), 4);
        let out = run.join("report.md");
        render_report(&run, &out).unwrap();
        let md = fs::read_to_string(out).unwrap();
        assert!(md.contains("from-dot") && md.contains("from-dash"));
    }
}
