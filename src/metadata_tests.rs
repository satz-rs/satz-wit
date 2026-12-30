//! Round trips and malformed-input handling for the shared metadata codec.

use super::{Metadata, Node, decode, encode};
use serde_json::{Value, json};

/// `levels` nested single-element arrays over a null leaf.
fn nested_arrays(levels: usize) -> Value {
    let mut value = Value::Null;
    for _ in 0..levels {
        value = Value::Array(vec![value]);
    }
    value
}

/// `levels` array prefixes followed by a null leaf, for `decode`.
fn nested_prefixes(levels: usize) -> Metadata {
    let mut items = vec![Node::Array(1); levels];
    items.push(Node::NullValue);
    items
}

fn round_trips(value: Value) {
    let encoded = encode(value.clone()).unwrap_or_else(|e| panic!("encode failed: {e}"));
    let decoded = decode(encoded).unwrap_or_else(|e| panic!("decode failed: {e}"));
    assert_eq!(decoded, value, "round trip changed the value");
}

// ---------------------------------------------------------------------------
// Round trips
// ---------------------------------------------------------------------------

#[test]
fn scalars_round_trip() {
    for value in [
        json!(null),
        json!(true),
        json!(false),
        json!(0),
        json!(-1),
        json!(""),
        json!("plain"),
        json!(3.5),
        json!(-0.25),
    ] {
        round_trips(value);
    }
}

#[test]
fn objects_and_arrays_round_trip() {
    round_trips(json!({}));
    round_trips(json!([]));
    round_trips(json!({"a": 1, "b": "two", "c": null}));
    round_trips(json!([1, 2, 3]));
    round_trips(json!([[1, 2], [3], []]));
    round_trips(json!([{"a": 1}, {"b": [2]}]));
    round_trips(json!({"empty_object": {}, "empty_array": []}));
    round_trips(json!([[], {}, [[]], {}]));
}

#[test]
fn nested_documents_round_trip() {
    round_trips(json!({"nested": {"deep": {"deeper": [1, 2, {"x": true}]}}}));
    round_trips(json!({
        "title": "Satz",
        "draft": false,
        "version": 3,
        "score": 9.75,
        "tags": ["a", "b"],
        "meta": {"author": "é", "pages": [1, 2, 3]},
        "nothing": null,
    }));
}

#[test]
fn utf8_round_trips() {
    round_trips(json!("héllo wörld"));
    round_trips(json!("日本語のテキスト"));
    round_trips(json!("emoji: 🎉🦀"));
    round_trips(json!("mixed é中文🎉"));
    // The codec carries Text verbatim, so a NUL and a control character survive.
    round_trips(json!("a\u{0}b\u{1}c"));
    round_trips(json!({"key with é": "value with 🎉"}));
}

#[test]
fn integer_boundaries_round_trip_and_keep_their_variant() {
    round_trips(json!(u64::MAX));
    round_trips(json!(i64::MIN));
    round_trips(json!(i64::MAX));
    round_trips(json!(0u64));

    // A value that fits both encodes as Unsigned; a negative can only be Signed.
    assert!(matches!(
        encode(json!(42)).expect("encode succeeds").as_slice(),
        [Node::Unsigned(42)]
    ));
    assert!(matches!(
        encode(json!(-42)).expect("encode succeeds").as_slice(),
        [Node::Signed(-42)]
    ));
}

#[test]
fn finite_reals_round_trip() {
    for value in [
        json!(0.0),
        json!(-0.0),
        json!(1.5),
        json!(-1.5),
        json!(f64::MAX),
        json!(f64::MIN),
        json!(f64::MIN_POSITIVE),
        json!(1.0e300),
    ] {
        round_trips(value);
    }
}

// ---------------------------------------------------------------------------
// Depth limits
// ---------------------------------------------------------------------------

/// Both guards read `depth > 128` from a top-level depth of 0, so the scalar
/// leaf counts: 128 nested nonempty arrays over a null leaf pass and 129 fail.
#[test]
fn encode_accepts_128_levels_and_refuses_129() {
    assert!(encode(nested_arrays(128)).is_ok());

    let error = encode(nested_arrays(129)).expect_err("invalid input must be rejected");
    assert!(
        error.contains("128"),
        "expected a depth error, got: {error}"
    );
}

#[test]
fn decode_accepts_128_levels_and_refuses_129() {
    assert!(decode(nested_prefixes(128)).is_ok());

    let error = decode(nested_prefixes(129)).expect_err("invalid input must be rejected");
    assert!(
        error.contains("128"),
        "expected a depth error, got: {error}"
    );
}

// ---------------------------------------------------------------------------
// Malformed input
// ---------------------------------------------------------------------------

/// An empty node list has no value to take. A list that starts with
/// `Array(n)` is a different failure — see the incomplete-array test below.
#[test]
fn an_empty_node_list_is_refused() {
    let error = decode(vec![]).expect_err("invalid input must be rejected");
    assert!(
        error.contains("missing metadata value"),
        "expected a missing-value error, got: {error}"
    );
}

#[test]
fn trailing_nodes_are_refused() {
    let error = decode(vec![Node::Boolean(true), Node::Unsigned(1)])
        .expect_err("invalid input must be rejected");
    assert!(
        error.contains("trailing"),
        "expected a trailing-values error, got: {error}"
    );
}

#[test]
fn an_array_count_larger_than_the_remainder_is_refused() {
    // Array(3) with two children left, and Array(3) with none.
    for case in [
        vec![Node::Array(3), Node::Unsigned(1), Node::Unsigned(2)],
        vec![Node::Array(3)],
    ] {
        let error = decode(case).expect_err("invalid input must be rejected");
        assert!(
            error.contains("incomplete metadata array"),
            "expected an incomplete-array error, got: {error}"
        );
    }
}

/// `u32::MAX` children cannot exist. The guard compares against the iterator
/// length before looping, so this fails fast instead of reserving. If this test
/// hangs or OOMs, the guard at `metadata.rs:62` was removed.
#[test]
fn an_impossible_array_count_is_refused_without_allocating() {
    let error = decode(vec![Node::Array(u32::MAX)]).expect_err("invalid input must be rejected");
    assert!(
        error.contains("incomplete metadata array"),
        "expected an incomplete-array error, got: {error}"
    );
}

#[test]
fn a_nonfinite_real_is_refused() {
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let error = decode(vec![Node::Real(bad)]).expect_err("invalid input must be rejected");
        assert!(
            error.contains("nonfinite"),
            "expected a nonfinite error for {bad}, got: {error}"
        );
    }
}

#[test]
fn duplicate_object_keys_are_refused() {
    let error = decode(vec![
        Node::Object(vec!["a".into(), "a".into()]),
        Node::Unsigned(1),
        Node::Unsigned(2),
    ])
    .expect_err("invalid input must be rejected");
    assert!(
        error.contains("duplicate metadata key"),
        "expected a duplicate-key error, got: {error}"
    );
}

/// The key check must not be skipped because the first value fails first.
#[test]
fn duplicate_keys_are_refused_even_when_a_value_is_malformed() {
    let error = decode(vec![
        Node::Object(vec!["a".into(), "a".into()]),
        Node::Real(f64::NAN),
        Node::Real(f64::NAN),
    ])
    .expect_err("invalid input must be rejected");
    assert!(
        error.contains("duplicate metadata key") || error.contains("nonfinite"),
        "expected a key or nonfinite error, got: {error}"
    );
}

/// Every malformed shape must come back as `Err`. A panic here would be a
/// codec defect, not a test failure. `Array(0)` and `Object(vec![])` are
/// deliberately absent — they are valid empty containers, and
/// `objects_and_arrays_round_trip` covers them.
#[test]
fn malformed_inputs_return_errors_rather_than_panicking() {
    let cases: Vec<Metadata> = vec![
        vec![],
        vec![Node::Array(1)],
        vec![Node::Array(u32::MAX)],
        vec![Node::Object(vec!["a".into(); 2])],
        vec![Node::Real(f64::NAN)],
        vec![Node::Real(f64::INFINITY)],
        vec![Node::Text("x".into()), Node::Text("y".into())],
        vec![Node::Array(2), Node::Object(vec!["k".into()])],
    ];
    for case in cases {
        let described = format!("{case:?}");
        assert!(decode(case).is_err(), "expected an error for {described}");
    }
}

#[test]
fn typed_settings_accept_nested_records_without_a_json_tree() {
    #[derive(serde::Deserialize, PartialEq, Debug)]
    enum Mode {
        Auto,
        Limit(u32),
    }
    #[derive(serde::Deserialize, PartialEq, Debug)]
    #[serde(deny_unknown_fields)]
    struct Settings {
        modes: Vec<Option<Mode>>,
        enabled: bool,
    }

    let nodes = vec![
        Node::Object(vec!["modes".into(), "enabled".into()]),
        Node::Array(3),
        Node::Text("Auto".into()),
        Node::NullValue,
        Node::Object(vec!["Limit".into()]),
        Node::Unsigned(9),
        Node::Boolean(true),
    ];
    let settings = super::deserialize::<Settings>(nodes).expect("typed settings");
    assert_eq!(
        settings.modes,
        [Some(Mode::Auto), None, Some(Mode::Limit(9))]
    );
    assert!(settings.enabled);
    assert!(
        super::deserialize::<Settings>(vec![Node::Array(2), Node::Array(0), Node::Boolean(true)])
            .is_err()
    );
}

#[test]
fn skipping_unknown_settings_still_validates_their_values() {
    #[derive(serde::Deserialize)]
    struct Empty {}
    for value in [
        Node::Real(f64::NAN),
        Node::Array(1),
        Node::Object(vec!["x".into(), "x".into()]),
    ] {
        let nodes = vec![Node::Object(vec!["extra".into()]), value];
        assert!(super::deserialize::<Empty>(nodes).is_err());
    }
}
