//! Review probes for 90d3b5e (rev-90d). A probe named `defect_*` is red
//! today and shows a finding; one named `sound_*` is green and records an
//! edge that was checked and holds.

use ldh_ir::{Address, AddressBase, Input, Layout, TraceRecord};

const MINIMAL: &str = r#"{"actors": [], "at": {"A": {"main": "yield"}}, "budget": null, "camera": {"x": 0, "y": 0}, "measured": null, "pools": {}, "rng": {"default": 1}, "scene": "A", "scene_fields": {}, "tick": 1, "vars": {"by": -3}}"#;

// ---- defects ------------------------------------------------------------

/// A duplicate key inside a record's map (`vars`) is taken last-wins with
/// no error, and the record then writes back as different bytes. The
/// layout's own maps (OrderedMap, Layout) refuse a duplicate key, and the
/// record's struct fields refuse a duplicate field; the BTreeMaps do not.
#[test]
fn defect_duplicate_key_in_a_record_map_is_refused() {
    let line = MINIMAL.replace(r#""by": -3"#, r#""by": -3, "by": 5"#);
    let got = TraceRecord::from_json_line(&line);
    assert!(
        got.is_err(),
        "accepted silently; writes back as {}",
        got.unwrap().to_json_line()
    );
}

/// `Address::offset` and `Address::base` are public, but serialization
/// writes the private spelling it was read or built with, so a changed
/// offset serializes as the old address.
#[test]
fn defect_address_written_after_changing_offset_is_the_new_address() {
    let mut a = Address::symbol("wX", 0);
    a.offset = 3;
    assert_eq!(serde_json::to_string(&a).unwrap(), r#""wX+3""#);
}

/// An address read as a JSON number whose public `base` is then set to a
/// symbol reaches `unreachable!` in `Serialize` (address.rs:128-130): a
/// panic from safe public API.
#[test]
fn defect_address_serialize_does_not_panic_on_a_public_field_change() {
    let mut a: Address = serde_json::from_str("49152").unwrap();
    a.base = AddressBase::Symbol("wX".into());
    let r = std::panic::catch_unwind(move || serde_json::to_string(&a));
    assert!(r.is_ok(), "serializing an Address panicked");
}

/// trace.rs's header says a record's one spelling is Python's
/// `json.dumps(record, sort_keys=True)`, which is what S2's retired `interp.py`
/// writes (line 1053). That call keeps `ensure_ascii=True`, so a non-ASCII
/// string is escaped; `to_json_line` writes it raw (json.rs: "Non-ASCII is
/// written as itself", which is right for layout.json, written with
/// `ensure_ascii=False`, and wrong for trace lines). No frozen trace has a
/// non-ASCII string yet, so this is latent.
#[test]
fn defect_non_ascii_in_a_record_is_spelled_as_python_writes_trace_lines() {
    // Built from parts so that no editor turns the escape into its
    // character (project/gotchas.md): the scene is `Caf` + backslash-u00e9.
    let escaped = format!("\"scene\": \"Caf{}u00e9\"", '\\');
    let line = MINIMAL.replace(r#""scene": "A""#, &escaped);
    let r = TraceRecord::from_json_line(&line).unwrap();
    assert_eq!(r.to_json_line(), line);
}

// ---- edges checked and sound --------------------------------------------

#[test]
fn sound_hostile_json_is_an_error_not_a_panic() {
    let deep = format!("{}{}", "[".repeat(100_000), "]".repeat(100_000));
    assert!(TraceRecord::from_json_line(&deep).is_err());
    let deep_obj = format!("{}1{}", "{\"a\": ".repeat(10_000), "}".repeat(10_000));
    assert!(Layout::from_json(&deep_obj).is_err());
    let huge = MINIMAL.replace(r#""by": -3"#, r#""by": 99999999999999999999999"#);
    assert!(TraceRecord::from_json_line(&huge).is_err());
    let float = MINIMAL.replace(r#""by": -3"#, r#""by": 1.0"#);
    assert!(TraceRecord::from_json_line(&float).is_err());
    let surrogate = MINIMAL.replace(r#""scene": "A""#, r#""scene": "\ud800""#);
    assert!(TraceRecord::from_json_line(&surrogate).is_err());
    let dup_field = MINIMAL.replace(r#""tick": 1"#, r#""tick": 1, "tick": 2"#);
    assert!(TraceRecord::from_json_line(&dup_field).is_err());
    let slot = r#"{"fields": {}, "gen": 256, "kind": "K", "slot": 0}"#;
    let actor = MINIMAL.replace(r#""actors": []"#, &format!(r#""actors": [{slot}]"#));
    assert!(TraceRecord::from_json_line(&actor).is_err());
    assert!(TraceRecord::from_json_line("").is_err());
    assert!(TraceRecord::from_json_line(&format!("{MINIMAL} x")).is_err());
    assert!(Input::from_json(r#"{"ticks": 1, "keys": [[0, ["turbo"]]], "pokes": []}"#).is_err());
    assert!(Layout::from_json(r#"{"x": {"address": "$C000", "type": "u64"}}"#).is_err());
    assert!(Layout::from_json(r#"{"x": {"address": -1, "type": "u8"}}"#).is_err());
}
