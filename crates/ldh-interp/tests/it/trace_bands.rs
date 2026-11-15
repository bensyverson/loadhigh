//! The trace's raster bands (06 ▸ Trace format; rulings ▸ Eighty-eighth
//! round 11, question 529 (b)): `bands: {target: [[line, value], …]}`
//! after each tick whose scene shows a band, each target the scene shows
//! with each screen line a band names and its raw value, by line; absent
//! while the scene shows none.

use std::collections::BTreeMap;

use ldh_ir::{BandLine, TraceRecord};

use crate::support::{input, parse_clean, run};

const HEAD: &str = "game T { target: dmg, edition: 1 }\n";
const ROAD: &str = "let ROAD: u8[4] = [1, 2, 3, 4]\nvar t: u8 = 0\n\
raster road scroll.x {\n  lines 0..4: ROAD[line & 3] +% t\n  lines 100..102: 9\n}\n\
raster lift scroll.y {\n  lines 20..22: t\n}\n\
raster hide show {\n  lines 142..144: false\n}\n";

fn records(src: &str, ticks: u32) -> Vec<TraceRecord> {
    let files = parse_clean("t.ldh", &format!("{HEAD}{src}"));
    run(&files, &input(ticks, &[])).unwrap_or_else(|e| panic!("{e:?}\n{src}"))
}

fn lines(pairs: &[(u8, i64)]) -> Vec<BandLine> {
    pairs
        .iter()
        .map(|&(line, value)| BandLine { line, value })
        .collect()
}

const SHOWS_ALL: &str = "scene S {\n  raster road\n  raster lift\n  raster hide\n  \
loop {\n    t = t + 1\n    yield\n  }\n}\nstart S\n";

/// Each target the scene shows, each line a band names with the value it
/// gave at the tick's phase 6 (`t` is 1 after the first tick), a `show`
/// as 0 or 1; the record's line spells it in its sorted place.
#[test]
fn a_scene_that_shows_bands_traces_each_targets_lines() {
    let r = records(&format!("{ROAD}{SHOWS_ALL}"), 2);
    let want = BTreeMap::from([
        (
            "scroll.x".to_owned(),
            lines(&[(0, 2), (1, 3), (2, 4), (3, 5), (100, 9), (101, 9)]),
        ),
        ("scroll.y".to_owned(), lines(&[(20, 1), (21, 1)])),
        ("show".to_owned(), lines(&[(142, 0), (143, 0)])),
    ]);
    assert_eq!(r[0].bands.as_ref(), Some(&want));
    assert_eq!(
        r[1].bands.as_ref().map(|b| b["scroll.y"].clone()),
        Some(lines(&[(20, 2), (21, 2)])),
        "the bands follow the state"
    );
    let line = r[0].to_json_line();
    assert!(
        line.contains(r#""bands": {"scroll.x": [[0, 2], [1, 3], "#)
            && line.contains(r#"[101, 9]], "scroll.y": [[20, 1], [21, 1]], "show": [[142, 0], [143, 0]]}, "budget": null"#),
        "{line}"
    );
}

/// Only the targets the scene shows are keys.
#[test]
fn only_the_shown_targets_are_traced() {
    let src = format!("{ROAD}scene S {{\n  raster lift\n  loop {{ yield }}\n}}\nstart S\n");
    let r = records(&src, 1);
    let keys: Vec<&str> = r[0]
        .bands
        .as_ref()
        .expect("bands")
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(keys, ["scroll.y"]);
}

/// A scene that shows no band has no `bands`, so a program with no raster
/// traces as before; after a `goto` from a scene that showed bands to one
/// that shows none, `bands` goes.
#[test]
fn a_scene_that_shows_no_band_has_no_bands() {
    let r = records(
        "var t: u8 = 0\nscene S {\n  loop {\n    t = t + 1\n    yield\n  }\n}\nstart S\n",
        1,
    );
    assert_eq!(r[0].bands, None);
    assert!(!r[0].to_json_line().contains("bands"));

    let src = format!(
        "{ROAD}scene A {{\n  raster road\n  yield\n  goto B\n}}\n\
scene B {{\n  loop {{ yield }}\n}}\nstart A\n"
    );
    let r = records(&src, 3);
    assert!(r[0].bands.is_some());
    assert_eq!(r[2].bands, None, "{:?}", r[2].bands);
}
