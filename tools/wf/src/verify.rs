// Ultracode verify policy. Decides which items from a plan or discovery wave
// are "findings" worth triggering a verify over. Kept narrow: an object with a
// `result` field whose value is "finding" counts. The plan's `findings_path`
// has already pointed us at the array; this function filters within it.

pub fn is_finding(item: &serde_json::Value) -> bool {
    match item.get("result").and_then(|v| v.as_str()) {
        Some(s) => s.eq_ignore_ascii_case("finding"),
        None => false,
    }
}
