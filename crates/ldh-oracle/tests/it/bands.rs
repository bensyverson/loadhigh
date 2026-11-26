//! A record's raster bands in the comparison (06 ▸ Trace format; question
//! 529 (b)): each band line is the path `bands.<target>.<line>`, compared
//! as any path is when the scope names it, and, like any traced path the
//! other side's layout leaves out, listed as not compared rather than
//! reported as a divergence. The spike ROMs trace no bands.

use std::collections::BTreeMap;

use ldh_ir::{BandLine, TraceRecord};
use ldh_oracle::{FieldValue, Scope, compare, flatten};

const BASE: &str = r#"{"actors": [], "at": {}, "budget": null, "camera": {"x": 0, "y": 0}, "measured": null, "pools": {}, "rng": {"default": 1}, "scene": "A", "scene_fields": {}, "tick": 1, "vars": {"by": 0}}"#;

fn record(bands: &[(&str, &[(u8, i64)])]) -> TraceRecord {
    let mut r = TraceRecord::from_json_line(BASE).unwrap();
    if !bands.is_empty() {
        r.bands = Some(
            bands
                .iter()
                .map(|(t, ls)| {
                    let ls = ls
                        .iter()
                        .map(|&(line, value)| BandLine { line, value })
                        .collect();
                    ((*t).to_owned(), ls)
                })
                .collect::<BTreeMap<_, _>>(),
        );
    }
    r
}

fn scope(fields: &[&str]) -> Scope {
    Scope {
        fields: fields.iter().map(|s| s.to_string()).collect(),
        ..Scope::default()
    }
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_flatten_names_each_band_line_by_target_and_line() {
    let r = record(&[("scroll.x", &[(0, 2), (100, 9)]), ("show", &[(143, 0)])]);
    let f = flatten(&r);
    let bands: Vec<(&str, &FieldValue)> = f
        .iter()
        .filter(|(k, _)| k.starts_with("bands."))
        .map(|(k, v)| (k.as_str(), v))
        .collect();
    assert_eq!(
        bands,
        [
            ("bands.scroll.x.0", &FieldValue::Int(2)),
            ("bands.scroll.x.100", &FieldValue::Int(9)),
            ("bands.show.143", &FieldValue::Int(0)),
        ]
    );
}

/// The ROM side gives no bands, and its layout names none: the
/// interpreter's band lines are listed as not compared, never as a
/// divergence.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_bands_the_other_side_lacks_are_not_compared_and_are_listed() {
    let ours = vec![record(&[("scroll.x", &[(0, 2)])])];
    let theirs = vec![record(&[])];
    let c = compare(&ours, &theirs, &scope(&["vars.by"]), "rom");
    assert!(c.agrees(), "{c:?}");
    assert!(
        c.not_compared.contains(&"bands.scroll.x.0".to_owned()),
        "{c:?}"
    );
}

/// Where both sides trace a band line and the scope names it, it is
/// compared.
#[test]
fn a_band_line_both_sides_trace_is_compared() {
    let ours = vec![record(&[("scroll.x", &[(0, 2), (1, 3)])])];
    let same = vec![record(&[("scroll.x", &[(0, 2), (1, 3)])])];
    let other = vec![record(&[("scroll.x", &[(0, 2), (1, 4)])])];
    let s = scope(&["bands.scroll.x.0", "bands.scroll.x.1"]);
    assert!(compare(&ours, &same, &s, "rom").agrees());
    let c = compare(&ours, &other, &s, "rom");
    let d = c.first().expect("a divergence");
    assert_eq!(
        (d.path.as_str(), &d.interpreter, &d.other),
        (
            "bands.scroll.x.1",
            &Some(FieldValue::Int(3)),
            &Some(FieldValue::Int(4))
        )
    );
}
