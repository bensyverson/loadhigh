//! A record's canvases in the comparison (06 ▸ Trace format ▸ Canvases in
//! the trace): each canvas's checksum and dirty count are the paths
//! `canvases.<name>.sum` and `.dirty`, compared as any path is, and a
//! record's JSON keeps the field only in a program that declares one.

use std::collections::BTreeMap;

use ldh_ir::{CanvasRecord, TraceRecord};
use ldh_oracle::{FieldValue, flatten};

const BASE: &str = r#"{"actors": [], "at": {}, "budget": null, "camera": {"x": 0, "y": 0}, "measured": null, "pools": {}, "rng": {"default": 1}, "scene": "A", "scene_fields": {}, "tick": 1, "vars": {}}"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_each_canvas_flattens_to_its_sum_and_dirty_count() {
    let mut r = TraceRecord::from_json_line(BASE).unwrap();
    r.canvases = Some(BTreeMap::from([(
        "pad".to_owned(),
        CanvasRecord {
            dirty: 3,
            sum: 0xBEEF,
        },
    )]));
    let f = flatten(&r);
    assert_eq!(f["canvases.pad.sum"], FieldValue::Int(0xBEEF));
    assert_eq!(f["canvases.pad.dirty"], FieldValue::Int(3));
}

#[test]
fn a_record_without_canvases_has_no_canvas_paths_and_keeps_its_json() {
    let r = TraceRecord::from_json_line(BASE).unwrap();
    assert!(flatten(&r).keys().all(|k| !k.starts_with("canvases")));
    assert!(!r.to_json_line().contains("canvases"));
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_records_canvases_round_trip_through_json() {
    let line = BASE.replace(
        r#""camera": {"x": 0, "y": 0},"#,
        r#""camera": {"x": 0, "y": 0}, "canvases": {"pad": {"dirty": 1, "sum": 2}},"#,
    );
    let r = TraceRecord::from_json_line(&line).unwrap();
    assert_eq!(
        r.canvases.as_ref().map(|c| c["pad"]),
        Some(CanvasRecord { dirty: 1, sum: 2 })
    );
    assert_eq!(TraceRecord::from_json_line(&r.to_json_line()).unwrap(), r);
}
