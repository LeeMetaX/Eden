// Small prompt templating helpers. Kept simple on purpose — the Workflow tool
// did not run a templating engine either, and anything complex belongs in the
// plan author's prompt text.

use crate::state::{FindingRef, State};

pub fn verify_prompt(source_phase: &str, item: &FindingRef, lens: &str) -> String {
    let lens_instruction = match lens {
        "reproduce" => {
            "Lens: reproduce. Re-run the recorded command yourself and report what you observe. \
             Confirm only if your observation matches the finding."
        }
        "refute" => {
            "Lens: refute. Try to show the finding is wrong, overstated or expected (a namespace \
             artifact, a default mode, a root-only path, a benign value). Confirm only if you \
             cannot refute it."
        }
        "correctness" => {
            "Lens: correctness. Reason only about whether the stated behaviour matches the spec."
        }
        "security" => {
            "Lens: security. Reason only about who could reach or abuse this, and what harm follows."
        }
        "perf" => "Lens: performance. Reason only about the cost profile under realistic load.",
        other => {
            return format!(
                "Lens: {other}. The plan provided this lens name but wf has no built-in \
                 instruction for it — treat it as a free-form framing and describe explicitly what \
                 you are checking.\n\nSource phase: {source_phase}\nFinding {fid}: {body}\n\n\
                 Return the verdict JSON.",
                fid = item.finding_id,
                body = serde_json::to_string(&item.item_json).unwrap_or_default()
            )
        }
    };
    format!(
        "You are a verifier agent in a wf run. The wave before you produced a finding:\n\n\
         Source phase: {source_phase}\n\
         Finding id:   {fid}\n\
         Finding body: {body}\n\n\
         {lens_instruction}\n\n\
         Return a JSON object with these keys:\n\
         - confirmed (bool): true if the finding stands under your lens, false if it does not\n\
         - observed  (string): what you actually saw or inferred, in your own words\n\
         - reasoning (string): one short paragraph explaining the verdict\n\
         - severity  (\"none\"|\"low\"|\"medium\"|\"high\"): how bad the finding is under this lens",
        fid = item.finding_id,
        body = serde_json::to_string(&item.item_json).unwrap_or_default(),
    )
}

pub fn discovery_nudge(original: &str, round: u32, seen_count: usize) -> String {
    format!(
        "{original}\n\n\
         === DISCOVERY ROUND {round} (ultracode loop-until-dry) ===\n\
         Earlier rounds of this phase have recorded {seen_count} finding{plural} across sibling \
         agents. Do NOT re-report anything that duplicates what was already found. Look \
         specifically for cases a prior round would have missed — different tool, different \
         assumption, a corner you didn't check. Return only NEW findings in the checks array (plus \
         pass/info entries that frame what you searched). If you cannot find anything new, return \
         an empty checks array.",
        original = original,
        round = round,
        seen_count = seen_count,
        plural = if seen_count == 1 { "" } else { "s" },
    )
}

pub fn critic_prompt(plan_name: &str, state: &State) -> String {
    let inventory: Vec<_> = state
        .history
        .iter()
        .map(|h| {
            serde_json::json!({
                "wave": h.wave,
                "phase": h.phase,
                "kind": format!("{:?}", h.kind).to_ascii_lowercase(),
                "agents": h.agents_requested,
                "findings": h.findings_count,
                "new_findings": h.new_findings,
                "verified_confirmed": h.verified_confirmed,
                "verified_refuted": h.verified_refuted,
            })
        })
        .collect();
    format!(
        "You are the completeness critic for wf run plan {plan_name:?}. The inventory below \
         summarises every wave so far. List surface a full execution of this plan should cover \
         that these waves do NOT. One sentence per gap. Do not run commands; list gaps only.\n\n\
         Inventory:\n{inv}\n\n\
         Return a JSON object with a `gaps` array of strings.",
        inv = serde_json::to_string_pretty(&inventory).unwrap_or_default()
    )
}
