// Finding signatures for loop-until-dry dedup.
//
// A signature must be stable across agents and across rounds: two agents that
// report the same finding in different key orders must produce the same
// signature. We canonicalize the JSON (sort object keys at every level) and
// hash with a simple FNV-1a 64-bit — not cryptographic, but good enough for
// in-run dedup where collision risk is a millionth of a percent on realistic
// inputs and the cost of a collision is one missed re-discovery.

use serde_json::{Map, Value};

pub fn signature(value: &Value) -> String {
    let canon = canonicalize(value);
    let s = serde_json::to_string(&canon).unwrap_or_default();
    format!("{:016x}", fnv1a(s.as_bytes()))
}

fn canonicalize(v: &Value) -> Value {
    match v {
        Value::Object(map) => {
            let mut out = Map::new();
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            for k in keys {
                out.insert(k.clone(), canonicalize(&map[k]));
            }
            Value::Object(out)
        }
        Value::Array(a) => Value::Array(a.iter().map(canonicalize).collect()),
        other => other.clone(),
    }
}

fn fnv1a(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn stable_across_key_order() {
        let a = json!({"id": "x", "evidence": "y", "result": "finding"});
        let b = json!({"result": "finding", "id": "x", "evidence": "y"});
        assert_eq!(signature(&a), signature(&b));
    }

    #[test]
    fn differs_on_value_change() {
        let a = json!({"id": "x", "result": "finding"});
        let b = json!({"id": "x", "result": "pass"});
        assert_ne!(signature(&a), signature(&b));
    }

    #[test]
    fn stable_through_nesting() {
        let a = json!({"outer": {"a": 1, "b": 2}});
        let b = json!({"outer": {"b": 2, "a": 1}});
        assert_eq!(signature(&a), signature(&b));
    }
}
