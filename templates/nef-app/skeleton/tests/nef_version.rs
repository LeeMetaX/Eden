//! Baseline tests shipped by the template (REQ-NEF-001). Story tests go in their own files.
use @@CRATE_IDENT@@::{NefVersion, NEF_FLOOR, NEF_TARGET};

#[test]
fn nef_parses_three_integer_parts() {
    assert_eq!(NefVersion::parse("6.7.14"), Some(NefVersion::new(6, 7, 14)));
    assert_eq!(NefVersion::parse("65535.0.0"), Some(NefVersion::new(65535, 0, 0)));
}

#[test]
fn nef_rejects_malformed_versions() {
    for text in ["", "6.7", "6.7.14.1", "6..14", "a.b.c", "6.7.-1", "+6.7.14", "6.7.14 ", "65536.0.0", "000001.0.0"] {
        assert_eq!(NefVersion::parse(text), None, "{text:?}");
    }
}

#[test]
fn nef_orders_major_then_minor_then_patch() {
    let chain = ["6.7.13", "6.7.14", "6.7.15", "6.8.0", "7.0.0"].map(|t| NefVersion::parse(t).unwrap());
    for pair in chain.windows(2) {
        assert!(pair[0] < pair[1], "{} < {}", pair[0], pair[1]);
    }
}

#[test]
fn nef_floor_is_6_7_14() {
    assert_eq!(NEF_FLOOR, NefVersion::new(6, 7, 14));
    assert!(!NefVersion::new(6, 7, 13).meets_floor());
    assert!(NefVersion::new(6, 7, 14).meets_floor());
}

#[test]
fn nef_target_meets_floor() {
    assert!(NEF_TARGET.meets_floor());
}
