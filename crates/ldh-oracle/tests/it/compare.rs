//! Comparison needs no gbcli (criterion jyI): each case builds both sides'
//! records by hand.

use ldh_ir::{ActorRecord, TraceRecord};
use ldh_oracle::{FieldValue, Scope, compare, flatten, owner_of};

const BASE: &str = r#"{"actors": [], "at": {"A": {"main": "yield"}}, "budget": null, "camera": {"x": 0, "y": 0}, "measured": null, "pools": {"P": 0}, "rng": {"default": 1}, "scene": "A", "scene_fields": {"s": 0}, "tick": 1, "vars": {"by": 0, "hidden": 0}}"#;

/// `n` records, record k's tick k, otherwise BASE.
fn run(n: u32) -> Vec<TraceRecord> {
    (1..=n)
        .map(|k| {
            let mut r = TraceRecord::from_json_line(BASE).unwrap();
            r.tick = k;
            r
        })
        .collect()
}

fn actor(kind: &str, slot: u8, x: i64) -> ActorRecord {
    ActorRecord {
        fields: [("pos.x".to_owned(), x)].into(),
        generation: 0,
        kind: kind.into(),
        slot,
    }
}

fn scope(fields: &[&str], live: &[&str]) -> Scope {
    Scope {
        fields: fields.iter().map(|s| s.to_string()).collect(),
        live: live.iter().map(|s| s.to_string()).collect(),
        ..Scope::default()
    }
}

fn int(v: i64) -> Option<FieldValue> {
    Some(FieldValue::Int(v))
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_flatten_names_every_compared_path() {
    let mut r = run(1).remove(0);
    r.actors.push(actor("Ball", 0, -5));
    let paths: Vec<String> = flatten(&r).into_keys().collect();
    assert_eq!(
        paths,
        [
            "actors.Ball[0].gen",
            "actors.Ball[0].pos.x",
            "camera.x",
            "camera.y",
            "pools.P",
            "rng.default",
            "scene",
            "scene_fields.s",
            "ticks",
            "vars.by",
            "vars.hidden",
        ]
    );
    assert_eq!(flatten(&r)["scene"], FieldValue::Name("A".into()));
    assert_eq!(flatten(&r)["actors.Ball[0].pos.x"], FieldValue::Int(-5));
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_owner_of_names_the_actor_of_an_actor_path() {
    assert_eq!(owner_of("actors.Ball[0].pos.x"), Some("actors.Ball[0]"));
    assert_eq!(owner_of("actors.Paddle[12].gen"), Some("actors.Paddle[12]"));
    assert_eq!(owner_of("vars.p1"), None);
    assert_eq!(owner_of("actors.Ball"), None);
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_identical_runs_agree() {
    let s = scope(&["ticks", "vars.by", "scene"], &[]);
    let c = compare(&run(5), &run(5), &s, "rom");
    assert!(c.agrees(), "{c:?}");
    assert_eq!((c.divergences, c.first()), (0, None));
    assert_eq!((c.interpreter_records, c.other_records), (5, 5));
    assert_eq!((c.fields, c.live), (3, 0));
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_the_first_divergence_names_its_tick_field_values_and_both_ats() {
    let ours = run(6);
    let mut theirs = run(6);
    for k in [2, 4] {
        theirs[k].vars.insert("by".into(), 7);
        theirs[k]
            .at
            .insert("A".into(), [("0".to_owned(), "Wait+3".to_owned())].into());
    }
    let c = compare(&ours, &theirs, &scope(&["vars.by"], &[]), "rom");
    assert!(!c.agrees());
    assert_eq!(c.divergences, 2);
    let first = c.first().expect("a divergence");
    assert_eq!(first.tick, 3);
    assert_eq!(first.path, "vars.by");
    assert_eq!(
        (first.interpreter.clone(), first.other.clone()),
        (int(0), int(7))
    );
    assert_eq!(first.interpreter_at["A"]["main"], "yield");
    assert_eq!(first.other_at["A"]["0"], "Wait+3");
    assert_eq!(c.paths.len(), 1);
    assert_eq!(c.paths[0].records, 2);
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_paths_are_listed_by_their_first_divergence() {
    let ours = run(6);
    let mut theirs = run(6);
    for r in &mut theirs[4..] {
        r.vars.insert("by".into(), 1);
    }
    theirs[1].scene_fields.insert("s".into(), 9);
    theirs[1].scene = "B".into();
    let s = scope(&["vars.by", "scene_fields.s", "scene"], &[]);
    let c = compare(&ours, &theirs, &s, "rom");
    let order: Vec<(&str, u32, usize)> = c
        .paths
        .iter()
        .map(|p| (p.first.path.as_str(), p.first.tick, p.records))
        .collect();
    assert_eq!(
        order,
        [("scene", 2, 1), ("scene_fields.s", 2, 1), ("vars.by", 5, 2)]
    );
    assert_eq!(c.divergences, 4);
    assert_eq!(c.first().unwrap().other, Some(FieldValue::Name("B".into())));
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_path_out_of_scope_is_not_compared_and_is_listed() {
    let ours = run(3);
    let mut theirs = run(3);
    theirs[0].vars.insert("hidden".into(), 5);
    let c = compare(&ours, &theirs, &scope(&["vars.by", "ticks"], &[]), "rom");
    assert!(c.agrees(), "{c:?}");
    assert!(c.not_compared.contains(&"vars.hidden".to_owned()));
    assert!(c.not_compared.contains(&"camera.x".to_owned()));
    assert!(!c.not_compared.contains(&"vars.by".to_owned()));
}

#[test]
fn a_live_actor_is_compared_by_liveness_then_by_fields_while_live_on_both() {
    let mut ours = run(4);
    let mut theirs = run(4);
    for r in &mut ours {
        r.actors.push(actor("Ball", 0, 3));
    }
    // Live on both sides at records 1 and 2 (x differs at 2), only ours
    // at 3 and 4: one liveness divergence each, and no field divergence.
    theirs[0].actors.push(actor("Ball", 0, 3));
    theirs[1].actors.push(actor("Ball", 0, 4));
    let s = scope(
        &["actors.Ball[0].pos.x", "actors.Ball[0].gen"],
        &["actors.Ball[0]"],
    );
    let c = compare(&ours, &theirs, &s, "rom");
    assert_eq!(c.live, 1);
    let paths: Vec<(&str, u32, usize)> = c
        .paths
        .iter()
        .map(|p| (p.first.path.as_str(), p.first.tick, p.records))
        .collect();
    assert_eq!(
        paths,
        [
            ("actors.Ball[0].pos.x", 2, 1),
            ("actors.Ball[0].live", 3, 2)
        ]
    );
    let live = &c.paths[1].first;
    assert_eq!(
        (live.interpreter.clone(), live.other.clone()),
        (int(1), int(0))
    );
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_an_actor_with_no_liveness_is_compared_whenever_the_scope_names_it() {
    let ours = run(2);
    let mut theirs = run(2);
    for r in &mut theirs {
        r.actors.push(actor("Ball", 0, 3));
    }
    let c = compare(
        &ours,
        &theirs,
        &scope(&["actors.Ball[0].pos.x"], &[]),
        "rom",
    );
    let first = c.first().expect("a divergence");
    assert_eq!(
        (first.tick, first.path.as_str()),
        (1, "actors.Ball[0].pos.x")
    );
    assert_eq!(
        (first.interpreter.clone(), first.other.clone()),
        (None, int(3))
    );
    assert_eq!(c.divergences, 2);
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_runs_of_different_lengths_compare_their_common_records_and_do_not_agree() {
    let c = compare(&run(5), &run(3), &scope(&["ticks"], &[]), "rom");
    assert_eq!((c.interpreter_records, c.other_records), (5, 3));
    assert_eq!(c.divergences, 0);
    assert!(!c.agrees());
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_the_report_names_the_first_tick_field_both_values_and_both_ats() {
    let ours = run(4);
    let mut theirs = run(4);
    theirs[2].vars.insert("by".into(), -2);
    theirs[2]
        .at
        .insert("A".into(), [("0".to_owned(), "Loop+2".to_owned())].into());
    let c = compare(&ours, &theirs, &scope(&["vars.by", "ticks"], &[]), "rom");
    let text = c.to_string();
    for want in [
        "4 records",
        "2 fields",
        "divergences 1",
        "first divergence: tick 3, vars.by: interpreter 0, rom -2",
        "interpreter at A.main yield",
        "rom at A.0 Loop+2",
        "vars.by: first at tick 3 (interpreter 0, rom -2), 1 record",
        "not compared: ",
        "vars.hidden",
    ] {
        assert!(text.contains(want), "missing {want:?} in:\n{text}");
    }
    let agree = compare(&ours, &ours, &scope(&["vars.by"], &[]), "rom").to_string();
    assert!(agree.contains("divergences 0"), "{agree}");
    assert!(!agree.contains("first divergence"), "{agree}");
    let short = compare(&ours, &ours[..2], &scope(&["vars.by"], &[]), "rom").to_string();
    assert!(
        short.contains("records differ: interpreter 4, rom 2"),
        "{short}"
    );
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_an_absent_value_is_named_absent_in_the_report() {
    let ours = run(1);
    let mut theirs = run(1);
    theirs[0].actors.push(actor("Ball", 0, 3));
    let text = compare(
        &ours,
        &theirs,
        &scope(&["actors.Ball[0].pos.x"], &[]),
        "rom",
    )
    .to_string();
    assert!(
        text.contains("actors.Ball[0].pos.x: interpreter absent, rom 3"),
        "{text}"
    );
}

/// Leaf emtvDw: an actor whose slot lies in one scene's arm of the union
/// (scoped to it, `actors.M[0].`) has its liveness compared only while
/// both sides are in that scene; out of it the byte is another scene's
/// (the built r19-m ROM's L and M share a slot address). In its scene
/// a liveness difference is still reported.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_scoped_actors_liveness_is_compared_only_in_its_scene() {
    let a = run(2);
    let mut b = run(2);
    for r in &mut b {
        r.actors.push(actor("M", 0, 0));
    }
    let mut s = scope(&["actors.M[0].pos.x"], &["actors.M[0]"]);
    s.scoped.push(("actors.M[0].".into(), "B".into()));
    let v = compare(&a, &b, &s, "rom");
    assert!(v.agrees(), "{v}");
    let (mut a2, mut b2) = (a.clone(), b.clone());
    for r in a2.iter_mut().chain(b2.iter_mut()) {
        r.scene = "B".into();
    }
    let v = compare(&a2, &b2, &s, "rom");
    assert_eq!(v.first().map(|d| d.path.as_str()), Some("actors.M[0].live"));
}
