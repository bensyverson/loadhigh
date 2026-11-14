//! The run `ldh run` and `ldh trace` make (session.rs): gbcli's key events
//! as held sets, the options a run starts with, and the loop that plays it.

use std::fs;
use std::num::NonZeroU16;

use gbcli_protocol::parse_keys;
use ldh_interp::{Control, Interp, Limit, RunEnd, RunError, RunOptions, drive, key_changes};
use ldh_ir::{Button, Input, KeyChange};

use crate::support::{check, fixtures, parse_clean};

fn change(tick: u32, held: &[Button]) -> KeyChange {
    KeyChange {
        tick,
        held: held.to_vec(),
    }
}

#[test]
fn a_key_script_becomes_the_held_set_at_each_tick_it_changes() {
    let events = parse_keys("A@10 START@10 -A@12 -START@20").unwrap();
    let keys = key_changes(&events, 100);
    assert_eq!(
        keys.changes,
        vec![
            change(10, &[Button::A, Button::Start]),
            change(12, &[Button::Start]),
            change(20, &[]),
        ]
    );
    assert!(keys.unapplied.is_empty());
}

#[test]
fn events_out_of_order_sort_by_tick_and_keep_script_order_within_one() {
    let events = parse_keys("B@8 -A@5 A@3 A@5 -B@9").unwrap();
    // At tick 5 the release comes first, so A stays held.
    let keys = key_changes(&events, 100);
    assert_eq!(
        keys.changes,
        vec![
            change(3, &[Button::A]),
            change(8, &[Button::A, Button::B]),
            change(9, &[Button::A]),
        ]
    );
}

#[test]
fn a_press_and_release_at_one_tick_and_a_release_of_nothing_change_nothing() {
    let events = parse_keys("A@5 -A@5 -B@7").unwrap();
    assert_eq!(key_changes(&events, 100).changes, vec![]);
}

#[test]
fn events_at_or_past_the_last_tick_are_unapplied() {
    let events = parse_keys("A@1 -A@10 B@11").unwrap();
    let keys = key_changes(&events, 10);
    assert_eq!(keys.changes, vec![change(1, &[Button::A])]);
    let unapplied: Vec<String> = keys.unapplied.iter().map(|e| e.to_string()).collect();
    assert_eq!(unapplied, ["-A@10", "B@11"]);
}

/// The key script `ldh trace --keys` takes for a frozen case's input.json:
/// each change as presses and releases at its tick.
fn script_of(input: &Input) -> String {
    let mut held: Vec<Button> = Vec::new();
    let mut tokens = Vec::new();
    for k in &input.keys {
        for b in &held {
            if !k.held.contains(b) {
                tokens.push(format!("-{b:?}@{}", k.tick));
            }
        }
        for b in &k.held {
            if !held.contains(b) {
                tokens.push(format!("{b:?}@{}", k.tick));
            }
        }
        held.clone_from(&k.held);
    }
    tokens.join(" ")
}

#[test]
fn every_pong_case_without_pokes_round_trips_through_a_key_script() {
    for case in ["pong-idle", "pong-mash", "pong-rally", "pong-track"] {
        let dir = fixtures().join("traces").join(case);
        let input = Input::from_json(&fs::read_to_string(dir.join("input.json")).unwrap()).unwrap();
        assert!(input.pokes.is_empty(), "{case}");
        let events = parse_keys(&script_of(&input)).unwrap();
        assert_eq!(
            key_changes(&events, input.ticks).changes,
            input.keys,
            "{case}"
        );
    }
}

fn pong() -> String {
    fs::read_to_string(fixtures().join("programs/pong.ldh")).unwrap()
}

#[test]
fn a_run_starts_in_the_scene_its_options_name() {
    let files = parse_clean("pong.ldh", &pong());
    let checked = check(&files);
    let options = RunOptions {
        scene: Some("Play".into()),
        ..RunOptions::default()
    };
    let mut interp = Interp::start(&checked, &options).unwrap();
    assert_eq!(interp.scene(), "Play");
    interp.tick(&[]).unwrap();
    assert_eq!(interp.record().scene, "Play");
}

#[test]
fn an_unknown_scene_is_refused_naming_the_scenes() {
    let files = parse_clean("pong.ldh", &pong());
    let checked = check(&files);
    let options = RunOptions {
        scene: Some("Nope".into()),
        ..RunOptions::default()
    };
    match Interp::start(&checked, &options) {
        Err(e @ RunError::UnknownScene { .. }) => assert_eq!(
            e.to_string(),
            "no scene `Nope`; the game's scenes: Play, Result, Title"
        ),
        other => panic!("{:?}", other.map(|_| ())),
    }
}

#[test]
fn a_rand_seed_sets_the_default_streams_state_at_power_on() {
    let files = parse_clean("pong.ldh", &pong());
    let checked = check(&files);
    let options = RunOptions {
        rand_seed: NonZeroU16::new(7),
        ..RunOptions::default()
    };
    let mut interp = Interp::start(&checked, &options).unwrap();
    interp.tick(&[]).unwrap();
    assert_eq!(interp.record().rng["default"], 7);
}

const LONG_TICK: &str = "\
game Demo { target: dmg, edition: 1 }
var x: u16 = 0
scene Play {
  repeat 100 { x += 1 }
  wait 1
}
start Play
";

#[test]
fn a_tick_past_the_step_budget_stops_with_the_limit() {
    let files = parse_clean("long.ldh", LONG_TICK);
    let checked = check(&files);
    let options = RunOptions {
        step_budget: 50,
        ..RunOptions::default()
    };
    let mut interp = Interp::start(&checked, &options).unwrap();
    match interp.tick(&[]) {
        Err(RunError::Limit {
            tick: 0,
            limit: Limit::StepBudget,
            ..
        }) => {}
        other => panic!("{other:?}"),
    }
    // The default budget runs it.
    let mut interp = Interp::start(&checked, &RunOptions::default()).unwrap();
    interp.tick(&[]).unwrap();
}

#[test]
fn drive_plays_the_input_and_stops_when_the_host_says() {
    let files = parse_clean("pong.ldh", &pong());
    let checked = check(&files);
    let input = Input {
        ticks: 50,
        keys: vec![],
        pokes: vec![],
    };
    let mut interp = Interp::new(&checked).unwrap();
    let mut seen = 0;
    let end = drive(&mut interp, &input, &mut |i| {
        seen += 1;
        if i.ticks() == 20 {
            Control::Stop
        } else {
            Control::Go
        }
    })
    .unwrap();
    assert_eq!(
        (end, seen, interp.ticks()),
        (RunEnd::Stopped { ticks: 20 }, 20, 20)
    );
    let end = drive(&mut interp, &input, &mut |_| Control::Go).unwrap();
    assert_eq!((end, interp.ticks()), (RunEnd::Finished, 50));
}
