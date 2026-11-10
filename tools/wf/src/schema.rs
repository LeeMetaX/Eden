// Result validation. Deliberately shallow: the removed Workflow tool's `schema`
// argument forced a tool-call, which an external binary can't do. What we CAN
// do locally is reject a result that doesn't have the top-level keys the plan
// requires, and reject non-objects. Deeper schema enforcement belongs in the
// agent's own prompt (and will be caught by the next wave reading the result).

use anyhow::{bail, Result};

pub fn check_required_keys(result: &serde_json::Value, required: &[String]) -> Result<()> {
    let obj = match result.as_object() {
        Some(o) => o,
        None => bail!("result is not a JSON object"),
    };
    for k in required {
        if !obj.contains_key(k) {
            bail!("result is missing required key '{}'", k);
        }
    }
    Ok(())
}
