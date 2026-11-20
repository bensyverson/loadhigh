//! Rulings ▸ Hundred-eighteenth round 1 (question 925 (a), applying
//! question 247 (a)): a record traces an array's leaves where the layout
//! places some, as it traces `maps` and `stream` (TraceShape::from_layout),
//! under the lowering's leaf paths (`tracks[0].note`,
//! `piece.patterns[0].parts[1].resting`): in `vars`, `scene_fields` and an
//! actor's fields, nested, and in `wrote`. A run whose shape asks for none
//! (`ldh trace`, the frozen traces) records none.

use std::collections::BTreeMap;

use ldh_interp::TraceShape;
use ldh_ir::{Layout, TraceRecord};

use crate::support::{input, parse_clean, run, run_shaped};

const PROGRAM: &str = "game A { target: dmg, edition: 1 }
record Step { note: u8 = 0, len: u8 = 0 }
record Part { steps: Step[2], resting: bool = false }
union U { A(x: u8 = 4), B(y: u16 = 0) }
var log: u8[3]
var parts: Part[2]
var spots: v2[2]
var us: U[2]
actor Hero 8x8 {
  bag: u8[2] = [5, 6]
  every frame { bag[1] += 1 }
}
sprite lead 16x16 (rest)
  part who (a, b)
actor Singer 16x16 sprite lead { }
scene S {
  grid: i8[2] = [0, 0]
  spawn Hero(pos: (8, 8))
  spawn Singer(pos: (16, 24))
  every frame {
    log[1] += 2
    parts[1].steps[0].note += 1
    parts[0].resting = true
    grid[1] -= 1
    us[1] = U.B(y: 300)
    lead.who = .b
  }
  loop { yield }
}
start S
";

fn arrays() -> TraceShape {
    TraceShape {
        arrays: true,
        ..TraceShape::default()
    }
}

fn records(shape: TraceShape, ticks: u32) -> Vec<TraceRecord> {
    let files = parse_clean("a.ldh", PROGRAM);
    run_shaped(&files, &input(ticks, &[]), shape).unwrap_or_else(|e| panic!("{e:?}"))
}

/// The keys of `m` holding an element (a `[` past the owner).
fn elements(m: &BTreeMap<String, i64>) -> Vec<(String, i64)> {
    m.iter()
        .filter(|(k, _)| k.contains('['))
        .map(|(k, v)| (k.clone(), *v))
        .collect()
}

fn pairs(want: &[(&str, i64)]) -> Vec<(String, i64)> {
    want.iter().map(|(k, v)| ((*k).to_owned(), *v)).collect()
}

#[test]
fn a_layout_placing_an_element_asks_for_arrays_and_an_actor_slot_does_not() {
    let shape = |text: &str| TraceShape::from_layout(&Layout::from_json(text).unwrap());
    let head = r#""$ready": "[wReady] == 1", "ticks": { "address": "$C001", "type": "u32" }"#;
    let with =
        |path: &str| format!(r#"{{ {head}, "{path}": {{ "address": "$C010", "type": "u8" }} }}"#);
    for path in [
        "vars.log[0]",
        "vars.parts[1].steps[0].note",
        "scene_fields.grid[1]",
        "actors.Hero[0].bag[1]",
    ] {
        assert!(shape(&with(path)).arrays, "{path}");
    }
    for path in ["vars.n", "actors.Hero[0].hp", "maps.level.r1c2"] {
        assert!(!shape(&with(path)).arrays, "{path}");
    }
}

#[test]
fn a_record_traces_every_element_by_the_lowerings_leaf_paths() {
    let r = &records(arrays(), 2)[1];
    assert_eq!(
        elements(&r.vars),
        pairs(&[
            ("log[0]", 0),
            ("log[1]", 4),
            ("log[2]", 0),
            ("parts[0].resting", 1),
            ("parts[0].steps[0].len", 0),
            ("parts[0].steps[0].note", 0),
            ("parts[0].steps[1].len", 0),
            ("parts[0].steps[1].note", 0),
            ("parts[1].resting", 0),
            ("parts[1].steps[0].len", 0),
            ("parts[1].steps[0].note", 2),
            ("parts[1].steps[1].len", 0),
            ("parts[1].steps[1].note", 0),
            ("spots[0].x", 0),
            ("spots[0].y", 0),
            ("spots[1].x", 0),
            ("spots[1].y", 0),
            ("us[0]", 0),
            ("us[0].x", 4),
            ("us[1]", 1),
            ("us[1].y", 300),
        ])
    );
    assert_eq!(
        elements(&r.scene_fields),
        pairs(&[("grid[0]", 0), ("grid[1]", -2)])
    );
    let hero = r.actors.iter().find(|a| a.kind == "Hero").unwrap();
    assert_eq!(
        elements(&hero.fields),
        pairs(&[("bag[0]", 5), ("bag[1]", 7)])
    );
}

/// The default shape, `ldh trace`'s and the frozen traces', traces no
/// element: their records keep their bytes.
#[test]
fn a_run_whose_shape_asks_for_no_arrays_records_none() {
    let files = parse_clean("a.ldh", PROGRAM);
    let r = &run(&files, &input(2, &[])).unwrap()[1];
    assert!(elements(&r.vars).is_empty(), "{:?}", r.vars);
    assert!(elements(&r.scene_fields).is_empty());
    assert!(r.actors.iter().all(|a| elements(&a.fields).is_empty()));
    // What it did trace is all still there.
    assert!(!r.vars.contains_key("log"));
}

/// `wrote` names each element a statement wrote, as the record names it,
/// where the shape traces arrays; and a sprite part as the record's
/// `stream.sprites.<sprite>.variants.<part>`.
#[test]
fn wrote_names_an_element_and_a_part_by_their_record_paths() {
    let shape = TraceShape {
        arrays: true,
        lines: true,
        ..TraceShape::default()
    };
    let r = &records(shape, 2)[1];
    let wrote: Vec<&str> = r.wrote.iter().flatten().map(|w| w.path.as_str()).collect();
    for path in [
        "vars.log[1]",
        "vars.parts[1].steps[0].note",
        "vars.parts[0].resting",
        "scene_fields.grid[1]",
        "vars.us[1]",
        "vars.us[1].y",
        "actors.Hero[0].bag[1]",
        "stream.sprites.lead.variants.who",
    ] {
        assert!(wrote.contains(&path), "{path} in {wrote:?}");
    }
    // Without arrays in the shape, no element is a written leaf.
    let plain = TraceShape {
        lines: true,
        ..TraceShape::default()
    };
    let r = &records(plain, 2)[1];
    assert!(
        r.wrote
            .iter()
            .flatten()
            .all(|w| !w.path.starts_with("vars.log")),
        "{:?}",
        r.wrote
    );
}

/// A scenario's poke reaches any leaf the layout places, as the ROM's
/// write does: an element, a record's field below one, an actor's
/// element, a scene field's (it reached a scalar or a `v2`'s axis alone,
/// gotchas 2026-11-15); a path naming no leaf is still refused.
#[test]
fn a_poke_reaches_an_element_and_a_records_leaf() {
    use ldh_ir::{Poke, PokeGroup};
    let files = parse_clean("a.ldh", PROGRAM);
    let poke = |path: &str, raw: i64| Poke {
        path: path.into(),
        raw,
    };
    let mut inp = input(3, &[]);
    inp.pokes = vec![PokeGroup {
        tick: 1,
        pokes: vec![
            poke("vars.log[2]", 9),
            poke("vars.parts[0].steps[1].len", 4),
            poke("vars.spots[1].y", 12),
            poke("vars.us[0].x", 33),
            poke("scene_fields.grid[0]", -5),
            poke("actors.Hero[0].bag[0]", 77),
        ],
    }];
    let r = &run_shaped(&files, &inp, arrays()).unwrap()[2];
    assert_eq!(r.vars["log[2]"], 9);
    assert_eq!(r.vars["parts[0].steps[1].len"], 4);
    assert_eq!(r.vars["spots[1].y"], 12);
    assert_eq!(r.vars["us[0].x"], 33);
    assert_eq!(r.scene_fields["grid[0]"], -5);
    let hero = r.actors.iter().find(|a| a.kind == "Hero").unwrap();
    assert_eq!(hero.fields["bag[0]"], 77);
    for bad in [
        "vars.log[4]",
        "vars.log",
        "vars.parts[0].steps",
        "vars.parts[0].nope",
        "vars.us[0].y",
    ] {
        let mut inp = input(2, &[]);
        inp.pokes = vec![PokeGroup {
            tick: 1,
            pokes: vec![poke(bad, 1)],
        }];
        let e = run_shaped(&files, &inp, arrays()).unwrap_err();
        assert!(format!("{e:?}").contains("BadPoke"), "{bad}: {e:?}");
    }
}
