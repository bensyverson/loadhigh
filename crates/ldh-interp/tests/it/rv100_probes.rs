//! Review rv100's probes of 55f818ac (the tear flag on Exec, the cut's
//! lift at phase 3, the fade-in drop, the flushed say share, a menu's
//! box-row blanking) and 5e658cfd's record `==` through World::present.
//! Each test asserts what the design gives; a red one is a finding.

use std::collections::BTreeMap;

use ldh_interp::{DebugCheck, RunError, TraceShape};
use ldh_ir::TraceRecord;

use crate::support::{input, parse_clean, run, run_shaped};

const GAME: &str = "game G { target: dmg, edition: 1 }\ntiles ts (empty, wall)\n";

fn shaped(src: &str, ticks: u32) -> Result<Vec<TraceRecord>, RunError> {
    let files = parse_clean("t.ldh", src);
    let shape = TraceShape {
        display: true,
        ..TraceShape::default()
    };
    run_shaped(&files, &input(ticks, &[]), shape)
}

/// `(backlog.visible, tear)` after each tick.
fn queue(src: &str, ticks: u32) -> Vec<(u32, u32)> {
    shaped(src, ticks)
        .unwrap_or_else(|e| panic!("{e:?}"))
        .iter()
        .map(|r| {
            let d = r.display.unwrap();
            (d.backlog.visible, d.tear)
        })
        .collect()
}

fn three_texts(indent: &str) -> String {
    let long = "x".repeat(60);
    (0..3)
        .map(|r| format!("{indent}text \"{long}\" at (0, {r})\n"))
        .collect()
}

#[track_caller]
fn torn_at(src: &str, ticks: u32, tick: u32) {
    match shaped(src, ticks) {
        Err(RunError::Debug {
            tick: t,
            check: DebugCheck::UnallowedTear,
        }) if t == tick => {}
        other => panic!("expected the tear's debug check at tick {tick}, got {other:?}"),
    }
}

fn vars(src: &str, ticks: u32) -> BTreeMap<String, i64> {
    let files = parse_clean("t.ldh", src);
    let r = run(&files, &input(ticks, &[])).unwrap_or_else(|e| panic!("{e:?}\n{src}"));
    r.last().expect("a record").vars.clone()
}

// ---- allow tear { }: what must not be opted in ------------------------------

/// A handler an `emit` inside the block enters runs inside it in the
/// emit's step; once it waits, it resumes later on its own trail, outside
/// any block, so its writes in tick 2 are not opted in.
#[test]
fn an_emitted_handler_resumed_later_is_not_opted_in() {
    let src = format!(
        "{GAME}scene Level {{\n  on Draw {{\n    wait 1\n{}  }}\n  wait 1\n  allow tear {{ emit Draw }}\n  wait 9\n}}\nstart Level\n",
        three_texts("    ")
    );
    torn_at(&src, 5, 2);
}

/// An actor spawned inside the block runs its script on its own trail
/// from the next tick: not opted in.
#[test]
fn a_spawned_actors_script_is_not_opted_in() {
    let src = format!(
        "{GAME}actor A 8x8 {{\n{}  loop {{ yield }}\n}}\nscene Level {{\n  wait 1\n  allow tear {{ spawn A }}\n  wait 9\n}}\nstart Level\n",
        three_texts("  ")
    );
    torn_at(&src, 5, 2);
}

/// A race whose branch leaves the block before the race ends: the race's
/// own `finally`, outside the block, calls a proc that writes; neither the
/// finally nor the call is opted in.
#[test]
fn a_proc_called_from_a_finally_after_the_block_is_not_opted_in() {
    let src = format!(
        "{GAME}proc draw() {{\n{}}}\nscene Level {{\n  wait 1\n  race {{\n    allow tear {{ yield }}\n  }} with {{ wait 99 }} finally {{ draw() }}\n  wait 9\n}}\nstart Level\n",
        three_texts("  ")
    );
    torn_at(&src, 5, 2);
}

/// A wait inside the block in a losing branch, then the race's abort:
/// the trail's writes after the race are not opted in.
#[test]
fn a_write_after_a_race_that_aborted_a_wait_inside_the_block_is_not_opted_in() {
    let src = format!(
        "{GAME}scene Level {{\n  race {{\n    allow tear {{ wait 99 }}\n  }} with {{ wait 1 }}\n{}  wait 9\n}}\nstart Level\n",
        three_texts("  ")
    );
    torn_at(&src, 5, 1);
}

// ---- allow tear { }: what must be opted in ----------------------------------

/// A `break` out of a race branch inside the block: the race's `finally`,
/// inside the block, runs as the exit aborts it, and is opted in.
#[test]
fn a_finally_inside_the_block_run_by_a_break_is_opted_in() {
    let src = format!(
        "{GAME}scene Level {{\n  loop {{\n    allow tear {{\n      race {{\n        wait 1\n        break\n      }} with {{ wait 99 }} finally {{\n{}      }}\n    }}\n  }}\n  wait 9\n}}\nstart Level\n",
        three_texts("        ")
    );
    assert_eq!(queue(&src, 3), [(0, 0), (65, 1), (0, 1)]);
}

/// A proc called inside the block whose body has a race with a
/// `finally`: the call's frames do not hold the block's marker, but the
/// call started inside it, so the finally is opted in.
#[test]
fn a_finally_in_a_proc_called_inside_the_block_is_opted_in() {
    let src = format!(
        "{GAME}proc draw() {{\n  race {{ }} with {{ }} finally {{\n{}  }}\n}}\nscene Level {{\n  wait 1\n  allow tear {{ draw() }}\n  wait 9\n}}\nstart Level\n",
        three_texts("    ")
    );
    match shaped(&src, 3) {
        Ok(_) => assert_eq!(queue(&src, 3), [(0, 0), (65, 1), (0, 1)]),
        // An empty race may not check or run; then this probe says nothing.
        Err(e) => panic!("{e:?}"),
    }
}

// ---- cut: the lift with a fade ------------------------------------------------

/// With a fade, the cut resumes at T + 2N and lifts at phase 3 there, as
/// `suspend others { wait 2N }` issued in T lifts at its issuer's turn.
#[test]
fn a_faded_cut_lifts_its_suspension_at_phase_3_as_suspend_others_does() {
    let prog = |stmt: &str| {
        format!(
            "{GAME}var n: u8 = 0\nvar m: u8 = 0\nactor P 8x8 {{\n  every 2 {{\n    n += 1\n  }}\n  loop {{ yield }}\n}}\nscene S {{\n  spawn P\n  wait 3\n  {stmt}\n  loop {{ yield }}\n}}\nstart S\n"
        )
    };
    let suspend = vars(&prog("suspend others {\n    wait 6\n  }"), 20)["n"];
    let cut = vars(&prog("cut fade 3 { m = 1 }"), 20)["n"];
    assert_eq!(cut, suspend);
}

// ---- record == through present ------------------------------------------------

/// A reference to a slot freed and reused by a new actor reads as none,
/// so a record holding it is not equal to one holding the new occupant,
/// alone or whole.
#[test]
fn a_reference_to_a_reused_slot_is_not_the_new_occupant_inside_a_record() {
    let src = format!(
        "{GAME}actor K 8x8 {{\n  loop {{ yield }}\n}}\npool ks: K[1]\nrecord R {{ k: K? }}\nvar alone: bool = true\nvar whole: bool = true\nvar dead: bool = false\nscene S {{\n  spawn K in ks\n  yield\n  let a = R(k: ks[0])\n  for e in ks {{\n    kill e\n  }}\n  yield\n  spawn K in ks\n  yield\n  let b = R(k: ks[0])\n  alone = a.k == b.k\n  whole = a == b\n  dead = a == R(k: none)\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let v = vars(&src, 6);
    assert_eq!([v["alone"], v["whole"], v["dead"]], [0, 0, 1], "{v:?}");
}

// ---- menu blanking ------------------------------------------------------------

/// A menu of seven items in a seven-row box blanks seven whole rows, 7 x
/// (20 + 5) + 8 = 183 > B = 170, in its first tick, with nothing else
/// queued: does the menu's own drawing tear the tick?
#[test]
#[ignore = "red probe: question 546, a menu's blanked box rows take no share of the write budget"]
fn a_menu_filling_a_seven_row_box_does_not_tear() {
    let src = format!(
        "{GAME}scene M {{\n  messages rows 7 at row 11\n  wait 1\n  let c = await menu [\"A\", \"B\", \"C\", \"D\", \"E\", \"F\", \"G\"]\n  wait 9\n}}\nstart M\n"
    );
    shaped(&src, 4).unwrap_or_else(|e| panic!("{e:?}"));
}

/// A menu `at` a column inside a box row whose items run past the box's
/// 20 columns: the row is written whole, so the menu still draws.
#[test]
fn a_horizontal_menu_past_the_box_width_draws() {
    crate::waits::passes(
        "scene M {\n  messages rows 4 at row 14\n  let c = await menu [\"AAAAAA\", \"BBBBBB\", \"CCCCCC\"] axis horizontal at (2, 14)\n  wait 9\n}\nstart M\n\
test T \"wide\" in M {\n  tick 2\n  expect shown(\"BBBBBB\")\n}\n",
    );
}

/// A 4-row box's menu after a 60-glyph text in the same tick: the text
/// is 65 and the menu's four whole rows 4 x 25, behind a header of 8,
/// 173 > B = 170. The control draws the same items outside the box.
#[test]
#[ignore = "red probe: question 546, a menu's blanked box rows take no share of the write budget"]
fn a_four_item_menu_after_a_text_in_its_tick_does_not_tear() {
    let prog = |at: &str| {
        format!(
            "{GAME}scene M {{\n  messages rows 4 at row 14\n  wait 1\n  text \"{}\" at (0, 14)\n  let c = await menu [\"A\", \"B\", \"C\", \"D\"]{at}\n  wait 9\n}}\nstart M\n",
            "x".repeat(60)
        )
    };
    shaped(&prog(" at (1, 2)"), 4).unwrap_or_else(|e| panic!("control: {e:?}"));
    shaped(&prog(""), 4).unwrap_or_else(|e| panic!("in the box: {e:?}"));
}
