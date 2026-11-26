//! A sprite's frame casts to and from an integer (Ben's ruling, 2026-11-24;
//! 04 ▸ 6, Revision 1901): `frame as u8` is the frame's index and `k as
//! hero` is frame `k` of `hero`. A `k` past the frame count is a run-time
//! stop, the debug check an index into an array is, and `as!` takes no
//! check.

use ldh_interp::{DebugCheck, RunError};
use ldh_ir::TraceRecord;

use crate::support::{input, parse_clean, run};

fn outcome(items: &str, script: &str) -> Result<Vec<TraceRecord>, RunError> {
    let source = format!(
        "game T {{ target: dmg, edition: 1 }}\nsprite hero 8x8 (a, b, c)\nsprite dot 8x8 (lit, dim)\n{items}\nscene S {{\n{script}\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let files = parse_clean("t.ldh", &source);
    run(&files, &input(2, &[]))
}

fn last(records: &[TraceRecord], name: &str) -> i64 {
    records.last().expect("a tick").vars[name]
}

#[test]
fn an_integer_cast_to_a_frame_is_that_frame_and_casts_back() {
    let items = "var k: u8 = 2\nvar f: hero = hero.a\nvar n: u8 = 9\nvar same: bool = false";
    let r = outcome(items, "f = k as hero\n  n = f as u8\n  same = f == hero.c").unwrap();
    assert_eq!(last(&r, "n"), 2);
    assert_eq!(last(&r, "same"), 1);
}

#[test]
fn the_first_and_last_frames_are_inside() {
    let items = "var k: u8 = 0\nvar f: hero = hero.b\nvar n: u8 = 9";
    let r = outcome(
        items,
        "f = k as hero\n  n = f as u8\n  k = 2\n  f = k as hero",
    )
    .unwrap();
    assert_eq!(last(&r, "n"), 0);
    assert_eq!(last(&r, "f"), 2);
}

#[test]
fn a_wider_integer_inside_the_frames_casts() {
    let items = "var k: u16 = 1\nvar f: hero = hero.a\nvar w: u16 = 0";
    let r = outcome(items, "f = k as hero\n  w = f as u16").unwrap();
    assert_eq!(last(&r, "w"), 1);
}

#[test]
fn an_index_past_the_frame_count_stops() {
    let items = "var k: u8 = 3\nvar f: hero = hero.a";
    match outcome(items, "f = k as hero") {
        Err(RunError::Debug {
            tick: 0,
            check: DebugCheck::Bounds { index: 3, len: 3 },
        }) => {}
        other => panic!("expected a bounds stop, got {other:?}"),
    }
}

#[test]
fn a_negative_or_wide_index_stops() {
    let items = "var k: i8 = -1\nvar f: hero = hero.a";
    match outcome(items, "f = k as hero") {
        Err(RunError::Debug {
            check: DebugCheck::Bounds { index: -1, len: 3 },
            ..
        }) => {}
        other => panic!("expected a bounds stop, got {other:?}"),
    }
    let items = "var k: u16 = 300\nvar f: hero = hero.a";
    match outcome(items, "f = k as hero") {
        Err(RunError::Debug {
            check: DebugCheck::Bounds { index: 300, len: 3 },
            ..
        }) => {}
        other => panic!("expected a bounds stop, got {other:?}"),
    }
}

#[test]
fn the_wrapping_cast_does_not_stop() {
    let items = "var k: u8 = 7\nvar f: hero = hero.a\nvar n: u8 = 0";
    let r = outcome(items, "f = k as! hero\n  n = f as u8").unwrap();
    assert_eq!(last(&r, "n"), 7);
}

#[test]
fn a_constant_cast_is_the_frame_it_names() {
    let items = "var f: hero = hero.a\nvar n: u8 = 9";
    let r = outcome(items, "f = 1 as hero\n  n = f as u8").unwrap();
    assert_eq!(last(&r, "n"), 1);
}

/// The frame count of a sprite from a sheet with animations is its listed
/// frames, the list the checker's `3 as lead` is refused against (its
/// frame_casts test): the last frame casts, the one past it stops.
fn sheet_outcome(k: u8) -> Result<Vec<TraceRecord>, RunError> {
    let source = format!(
        "game T {{ target: dmg, edition: 1 }}\nsprite lead 8x8 from \"lead.png\" (a, b, c) {{\n  run: [a, b] every 4\n  idle: [c] every 4\n}}\nvar k: u8 = {k}\nvar f: lead = lead.a\nvar n: u8 = 9\nscene S {{\n  f = k as lead\n  n = f as u8\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let files = parse_clean("t.ldh", &source);
    run(&files, &input(2, &[]))
}

#[test]
fn the_frame_count_of_a_sheet_sprite_with_animations_is_its_listed_frames() {
    assert_eq!(last(&sheet_outcome(2).unwrap(), "n"), 2);
    match sheet_outcome(3) {
        Err(RunError::Debug {
            check: DebugCheck::Bounds { index: 3, len: 3 },
            ..
        }) => {}
        other => panic!("expected a bounds stop at 3 of 3, got {other:?}"),
    }
}

/// A frame is matched by its index: `match f as u8` takes number arms.
#[test]
fn a_frame_matched_by_its_index_takes_the_arm() {
    let items = "var f: hero = hero.b\nvar n: u8 = 9";
    let script =
        "match f as u8 {\n    0 => { n = 10 }\n    1 => { n = 11 }\n    _ => { n = 12 }\n  }";
    let r = outcome(items, script).unwrap();
    assert_eq!(last(&r, "n"), 11);
}

#[test]
fn an_actors_frame_is_set_by_the_cast() {
    let items = "var k: u8 = 2\nvar seen: u8 = 9\nactor H 8x8 sprite hero {\n  every frame {\n    frame = k as hero\n    seen = frame as u8\n  }\n}";
    let r = outcome(items, "spawn H(pos: (8, 8))\n  wait 1").unwrap();
    assert_eq!(last(&r, "seen"), 2);
}

#[test]
fn an_actors_frame_past_the_count_stops() {
    let items = "var k: u8 = 5\nactor H 8x8 sprite hero {\n  every frame { frame = k as hero }\n}";
    match outcome(items, "spawn H(pos: (8, 8))\n  wait 1") {
        Err(RunError::Debug {
            check: DebugCheck::Bounds { index: 5, len: 3 },
            ..
        }) => {}
        other => panic!("expected a bounds stop, got {other:?}"),
    }
}
