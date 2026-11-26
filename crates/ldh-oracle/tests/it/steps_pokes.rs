//! Leaf CLMZta: the pokes that carry a test's writes between two ticks
//! from the interpreter's record to the ROM (ldh-oracle steps.rs ▸
//! pokes_between), and what they refuse by name.

use std::collections::BTreeMap;

use ldh_ir::{ActorRecord, Camera, Layout, Poke, TraceRecord};
use ldh_oracle::gbcli::{Plan, Symbols, pokes_between};

const SYM: &str = "00:c000 wTicks\n00:C002 wScene\n00:C003 wP1\n00:C004 wRng\n";

const LAYOUT: &str = r#"{
  "ticks": {"address": "wTicks", "type": "u16"},
  "scene": {"address": "wScene", "type": "enum:Title,Play"},
  "vars.p1": {"address": "wP1", "type": "u8"},
  "rng.default": {"address": "wRng", "type": "u16"},
  "actors.Ball[0].gen": {"address": "$D041", "type": "u8"},
  "actors.Ball[0].pos.x": {"address": "$D042", "type": "px"}
}"#;

fn plan() -> Plan {
    Plan::new(&Layout::from_json(LAYOUT).unwrap(), &Symbols::parse(SYM)).unwrap()
}

fn record(p1: i64, x: Option<i64>) -> TraceRecord {
    let actors = x.map(|x| ActorRecord {
        kind: "Ball".into(),
        slot: 0,
        generation: 1,
        fields: BTreeMap::from([("pos.x".to_owned(), x)]),
    });
    TraceRecord {
        actors: actors.into_iter().collect(),
        at: BTreeMap::new(),
        bands: None,
        budget: None,
        camera: Camera::default(),
        canvases: None,
        display: None,
        maps: None,
        measured: None,
        music: None,
        pools: BTreeMap::new(),
        rng: BTreeMap::new(),
        scene: "Play".into(),
        scene_fields: BTreeMap::new(),
        sound: None,
        stream: None,
        tick: 3,
        vars: BTreeMap::from([("p1".to_owned(), p1), ("hidden".to_owned(), 0)]),
        wrote: None,
    }
}

#[test]
fn a_changed_placed_field_is_poked() {
    let pokes = pokes_between(&plan(), &record(1, Some(256)), &record(4, Some(512))).unwrap();
    let want = [
        Poke {
            path: "actors.Ball[0].pos.x".into(),
            raw: 512,
        },
        Poke {
            path: "vars.p1".into(),
            raw: 4,
        },
    ];
    assert_eq!(pokes, want);
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_nothing_changed_is_no_poke() {
    assert_eq!(
        pokes_between(&plan(), &record(1, None), &record(1, None)).unwrap(),
        []
    );
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_write_the_layout_does_not_place_is_refused_by_name() {
    let mut now = record(1, None);
    now.vars.insert("hidden".into(), 9);
    let why = pokes_between(&plan(), &record(1, None), &now).unwrap_err();
    assert!(why.contains("vars.hidden"), "{why}");
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_an_actor_begun_or_ended_is_refused_by_name() {
    let why = pokes_between(&plan(), &record(1, None), &record(1, Some(0))).unwrap_err();
    assert!(why.contains("spawns actors.Ball[0]"), "{why}");
    let why = pokes_between(&plan(), &record(1, Some(0)), &record(1, None)).unwrap_err();
    assert!(why.contains("ends actors.Ball[0]"), "{why}");
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_scene_change_is_refused() {
    let mut now = record(1, None);
    now.scene = "Title".into();
    let why = pokes_between(&plan(), &record(1, None), &now).unwrap_err();
    assert!(why.contains("scene"), "{why}");
}
