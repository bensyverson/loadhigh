//! A record's raster bands (06 ▸ Trace format; rulings ▸ Eighty-eighth
//! round 11, question 529 (b)): `bands: {target: [[line, value], …]}`, in
//! its sorted place between `at` and `budget`, present only when the scene
//! shows a band; each target's lines ascend, each once.

use std::collections::BTreeMap;

use ldh_ir::{BandLine, TraceRecord};

const BASE: &str = r#"{"actors": [], "at": {}, "budget": null, "camera": {"x": 0, "y": 0}, "measured": null, "pools": {}, "rng": {}, "scene": "A", "scene_fields": {}, "tick": 1, "vars": {}}"#;
const BANDS: &str = r#""bands": {"scroll.x": [[0, 2], [1, 3], [100, 255]], "show": [[136, 0]]}"#;

fn with_bands(bands: &str) -> String {
    BASE.replace(r#""at": {}, "#, &format!(r#""at": {{}}, {bands}, "#))
}

fn line(line: u8, value: i64) -> BandLine {
    BandLine { line, value }
}

#[test]
fn a_records_bands_round_trip_in_their_sorted_place() {
    let r = TraceRecord::from_json_line(BASE).unwrap();
    assert_eq!(r.bands, None);
    assert_eq!(r.to_json_line(), BASE);

    let text = with_bands(BANDS);
    let r = TraceRecord::from_json_line(&text).unwrap_or_else(|e| panic!("{e}: {text}"));
    let want = BTreeMap::from([
        (
            "scroll.x".to_owned(),
            vec![line(0, 2), line(1, 3), line(100, 255)],
        ),
        ("show".to_owned(), vec![line(136, 0)]),
    ]);
    assert_eq!(r.bands.as_ref(), Some(&want));
    assert_eq!(r.to_json_line(), text);
}

/// A scene that shows a band whose lines name none on the screen still
/// carries its target, with no lines.
#[test]
fn a_target_with_no_lines_round_trips() {
    let text = with_bands(r#""bands": {"scroll.y": []}"#);
    let r = TraceRecord::from_json_line(&text).unwrap();
    assert_eq!(
        r.bands,
        Some(BTreeMap::from([("scroll.y".to_owned(), vec![])]))
    );
    assert_eq!(r.to_json_line(), text);
}

#[test]
fn a_target_twice_is_refused() {
    let text = with_bands(r#""bands": {"show": [], "show": [[0, 1]]}"#);
    let err = TraceRecord::from_json_line(&text).unwrap_err();
    assert!(err.to_string().contains("duplicate key"), "{err}");
}

/// A record has one spelling, so a target's lines ascend and each is
/// named once.
#[test]
fn a_line_twice_or_out_of_order_is_refused() {
    for bands in [
        r#""bands": {"scroll.x": [[3, 1], [3, 2]]}"#,
        r#""bands": {"scroll.x": [[4, 1], [3, 2]]}"#,
    ] {
        let text = with_bands(bands);
        let err = TraceRecord::from_json_line(&text).expect_err(bands);
        assert!(err.to_string().contains("ascend"), "{bands}: {err}");
    }
}

/// A line is a scanline, a `u8`; a value past an `i64` or a line past a
/// `u8` is no record.
#[test]
fn a_line_past_a_byte_is_refused() {
    let text = with_bands(r#""bands": {"scroll.x": [[256, 1]]}"#);
    assert!(TraceRecord::from_json_line(&text).is_err());
}
