// Plan parsing. Plans are TOML, deliberately tiny and declarative.
//
// A plan has a name, an optional description, an `ultracode` flag, zero or
// more `[[phases]]`, a `[rules]` block for behaviour knobs, and optional
// `[schemas.<name>]` entries whose keys are the required top-level fields a
// result object must carry.

use anyhow::{bail, Result};
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Plan {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub ultracode: bool,
    #[serde(default)]
    pub phases: Vec<Phase>,
    #[serde(default)]
    pub rules: Rules,
    #[serde(default)]
    pub schemas: BTreeMap<String, SchemaSpec>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Phase {
    pub name: String,
    #[serde(default)]
    pub description: String,
    /// A phase has a flat agent list; fan-out over prior results is handled by
    /// ultracode's verify / discovery / critic insertion, not by the plan DSL.
    pub agents: Vec<AgentSpec>,
}

#[derive(Debug, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct AgentSpec {
    pub id: String,
    pub prompt: String,
    /// Optional named schema from `[schemas.<name>]`. If set, the agent's
    /// result file must be a JSON object containing every required key the
    /// schema names.
    #[serde(default)]
    pub schema: Option<String>,
    #[serde(default)]
    pub label: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rules {
    /// Lens prompts used when ultracode inserts a verify wave. `reproduce` and
    /// `refute` are the two defaults, chosen because they survived the model's
    /// own testing in earlier turns. Extend here for perspective-diverse
    /// verify (correctness / security / perf) on security findings.
    #[serde(default = "default_lenses")]
    pub lenses: Vec<String>,

    /// Max rounds of loop-until-dry re-discovery, inclusive. 0 disables.
    /// A "round" is one re-issue of the plan phase's agents after its
    /// initial run; the first run is not counted as a discovery round.
    #[serde(default)]
    pub discovery_rounds: u32,

    /// How many consecutive empty discovery rounds end the loop. Default 2.
    #[serde(default = "default_dry_streak")]
    pub dry_streak: u32,

    /// Append a completeness critic after the last explicit phase.
    #[serde(default = "default_true")]
    pub critic: bool,

    /// JSON-pointer-ish path to the array where findings live inside a result
    /// object. `$.checks` means `result["checks"]` is the array of items, each
    /// of which may carry a `result` field (expected values: `finding`,
    /// `info`, `pass`). `$` means the result itself is the array.
    #[serde(default = "default_findings_path")]
    pub findings_path: String,
}

/// Must match the per-field serde defaults: this is what a plan with no
/// `[rules]` table gets.
impl Default for Rules {
    fn default() -> Self {
        Rules {
            lenses: default_lenses(),
            discovery_rounds: 0,
            dry_streak: default_dry_streak(),
            critic: default_true(),
            findings_path: default_findings_path(),
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SchemaSpec {
    /// Required top-level keys on the result JSON.
    #[serde(default)]
    pub required: Vec<String>,
}

fn default_lenses() -> Vec<String> {
    vec!["reproduce".to_string(), "refute".to_string()]
}
fn default_dry_streak() -> u32 {
    2
}
fn default_true() -> bool {
    true
}
fn default_findings_path() -> String {
    "$.checks".to_string()
}

impl Plan {
    pub fn validate(&self) -> Result<()> {
        if self.name.is_empty() {
            bail!("plan.name must be non-empty");
        }
        if self.phases.is_empty() {
            bail!("plan.phases must contain at least one phase");
        }
        for (pi, p) in self.phases.iter().enumerate() {
            if p.name.is_empty() {
                bail!("phase {} has empty name", pi);
            }
            if p.agents.is_empty() {
                bail!("phase {} ({}) has no agents", pi, p.name);
            }
            let mut ids = std::collections::HashSet::new();
            for a in &p.agents {
                if a.id.is_empty() {
                    bail!("phase {} ({}): agent id must be non-empty", pi, p.name);
                }
                if !ids.insert(a.id.clone()) {
                    bail!("phase {} ({}): duplicate agent id {}", pi, p.name, a.id);
                }
                if a.prompt.is_empty() {
                    bail!(
                        "phase {} ({}) agent {}: prompt must be non-empty",
                        pi,
                        p.name,
                        a.id
                    );
                }
                if let Some(s) = &a.schema {
                    if !self.schemas.contains_key(s) {
                        bail!(
                            "phase {} ({}) agent {}: schema '{}' is not defined",
                            pi,
                            p.name,
                            a.id,
                            s
                        );
                    }
                }
            }
        }
        if self.rules.dry_streak == 0 && self.rules.discovery_rounds > 0 {
            bail!("rules.dry_streak must be >= 1 when discovery_rounds > 0");
        }
        Ok(())
    }

    /// The findings array inside a result, by the configured path. Supports
    /// `$.key` (single top-level key) or `$` (the whole value, must be an
    /// array). Anything more structured is outside this MVP's scope and would
    /// belong in the agent's own prompt.
    pub fn findings_in<'a>(&self, result: &'a serde_json::Value) -> &'a [serde_json::Value] {
        const EMPTY: &[serde_json::Value] = &[];
        let path = &self.rules.findings_path;
        if path == "$" {
            return match result.as_array() {
                Some(a) => a,
                None => EMPTY,
            };
        }
        if let Some(key) = path.strip_prefix("$.") {
            if let Some(v) = result.get(key) {
                if let Some(arr) = v.as_array() {
                    return arr;
                }
            }
        }
        EMPTY
    }
}
