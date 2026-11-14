//! Review rv86b's probes of commit af74f4cd: the visible lane, the scene
//! start's flush, the budget debug checks and the camera. A probe named
//! `rv86b_f…` is red and confirms a finding; one named `rv86b_ok_…` held
//! and records what was checked.

use ldh_interp::TraceShape;
use ldh_ir::TraceRecord;

use crate::support::{input, parse_clean, run_shaped};

const GAME: &str = "game G { target: dmg, edition: 1 }\ntiles ts (empty, wall)\n";

fn go(src: &str, ticks: u32) -> Result<Vec<TraceRecord>, ldh_interp::RunError> {
    let files = parse_clean("t.ldh", src);
    run_shaped(
        &files,
        &input(ticks, &[]),
        TraceShape {
            display: true,
            ..TraceShape::default()
        },
    )
}

fn queue(src: &str, ticks: u32) -> Vec<(u32, u32)> {
    go(src, ticks)
        .unwrap()
        .iter()
        .map(|r| {
            let d = r.display.unwrap();
            (d.backlog.visible, d.tear)
        })
        .collect()
}

fn texts(n: usize, glyphs: usize, row0: usize) -> String {
    let s = "x".repeat(glyphs);
    (0..n)
        .map(|i| format!("  text \"{s}\" at (0, {})\n", row0 + 3 * i))
        .collect()
}

/// F1. 04 §7 ▸ Scene start ▸ Tile data under `seamless` ▸ The order (Revision
/// 24): the new scene's first tick's whole group "is exempt from the over-B
/// rule and drains in order over as many ticks as it takes, counting no
/// tear, allowed or not". Here A leaves 65 in the backlog (allowed) and goes
/// seamless to B, whose first tick writes two entries of 65 (138 with H,
/// within B, so D-WRITES-EXCEED-BUDGET has nothing to say). Behind the
/// backlog B's group tears; the interpreter stops with UnallowedTear.
#[test]
#[ignore = "rv86b: F1 a seamless scene's first-tick group is not exempt from the tear check"]
fn rv86b_f1_seamless_first_tick_group_counts_no_tear() {
    let src = format!(
        "{GAME}scene A allow tear {{\n  wait 1\n{}  goto B seamless\n}}\n\
         scene B {{\n{}  wait 9\n}}\nstart A\n",
        texts(3, 60, 0),
        texts(2, 60, 10),
    );
    let q = queue(&src, 4);
    assert_eq!(q[2].1, 0, "B's first tick counts no tear: {q:?}");
}

/// F1, the same in a scene that allows tear: the interpreter counts the
/// tear 04 says is not counted, so the compared `display.tear` would differ
/// from a ROM built to 04 (view.rs's own test a_seamless_goto_keeps_the_budget
/// asserts the tear).
#[test]
#[ignore = "rv86b: F1 a seamless scene's first-tick group counts a tear"]
fn rv86b_f1_seamless_first_tick_tear_is_counted() {
    let src = format!(
        "{GAME}scene A {{\n  wait 1\n  goto B seamless\n}}\n\
         scene B allow tear {{\n{}  wait 9\n}}\nstart A\n",
        texts(3, 60, 0),
    );
    let q = queue(&src, 4);
    assert_eq!(q[2].1, 0, "B's first tick counts no tear: {q:?}");
}

/// F2. A write charged past B in a tick the implicit cut applies with the
/// display off (the start scene's tick 0) is applied unbudgeted, yet the
/// check fires at the write.
#[test]
#[ignore = "rv86b: F2 WriteOverBudget fires in a display-off (flushed) tick"]
fn rv86b_f2_long_text_at_tick_0_is_flushed_not_refused() {
    let src = format!(
        "{GAME}scene Level {{\n{}  wait 9\n}}\nstart Level\n",
        texts(1, 170, 0)
    );
    let r = go(&src, 2);
    assert!(r.is_ok(), "{:?}", r.err());
}

/// F2, in the `goto` tick, also flushed.
#[test]
#[ignore = "rv86b: F2 WriteOverBudget fires in the goto tick, which is flushed"]
fn rv86b_f2_long_text_in_the_goto_tick() {
    let src = format!(
        "{GAME}scene A {{\n  wait 1\n{}  goto B\n}}\nscene B {{\n  wait 9\n}}\nstart A\n",
        texts(1, 170, 0)
    );
    let r = go(&src, 3);
    assert!(r.is_ok(), "{:?}", r.err());
}

/// F1, the map draw: 04 Revision 24 ▸ The order queues a seamless scene's
/// map draw whole in its first tick (18 rows of 20 cells, about 450 with
/// headers), draining over about three ticks. The interpreter queues
/// nothing for it, so its `display.backlog.visible` reads 0 where the ROM's
/// would not.
#[test]
#[ignore = "rv86b: F1 a seamless scene's map draw is not queued"]
fn rv86b_f1_seamless_map_draw_is_queued() {
    let row = ".".repeat(20);
    let rows = vec![row; 18].join("\n");
    let src = format!(
        "{GAME}map m cell 8 ram legend {{ '.': empty }} \"\"\"\n{rows}\n\"\"\"\n\
         scene A {{\n  wait 1\n  goto B seamless\n}}\n\
         scene B {{\n  map m\n  wait 9\n}}\nstart A\n"
    );
    let q = queue(&src, 3);
    assert!(q[2].0 > 0, "the map draw waits in the backlog: {q:?}");
}

/// F3 (docs). 04 §7 makes "a dynamic group over B" outside `allow tear` a
/// debug error, and question 453 (a) says the tear check differs from that
/// only for a group within B torn behind an opted-in backlog. A group of one
/// entry charged 165 (160 glyphs) is 173 with H, over B, yet never tears
/// (H drains alone, then the entry), so it runs with no error: a second
/// difference 453 (a) does not name.
#[test]
#[ignore = "rv86b: F3 a one-entry group over B is no error, which 453 (a) does not name"]
fn rv86b_f3_one_entry_group_over_b() {
    let src = format!(
        "{GAME}scene L {{\n  wait 1\n{}  wait 9\n}}\nstart L\n",
        texts(1, 160, 0)
    );
    assert!(
        go(&src, 3).is_err(),
        "04 §7: a group over B outside allow tear"
    );
}

/// An entry charged exactly B: the header drains alone (lag, not a tear),
/// then the entry.
#[test]
#[ignore = "rv86b: sound — an entry charged exactly B drains, no error"]
fn rv86b_ok_entry_exactly_b() {
    let src = format!(
        "{GAME}scene L {{\n  wait 1\n{}  wait 9\n}}\nstart L\n",
        texts(1, 165, 0)
    );
    assert_eq!(queue(&src, 3), [(0, 0), (170, 0), (0, 0)]);
}

/// A group charged exactly B drains in one tick.
#[test]
#[ignore = "rv86b: sound — a group exactly at B drains whole"]
fn rv86b_ok_group_exactly_b() {
    let src = format!(
        "{GAME}scene L {{\n  wait 1\n{}  wait 9\n}}\nstart L\n",
        texts(1, 157, 0)
    );
    assert_eq!(queue(&src, 2), [(0, 0), (0, 0)]);
}

/// `center` of a text wider than the screen, and text in a hud scene.
#[test]
#[ignore = "rv86b: sound — center wider than the screen, text in a hud scene"]
fn rv86b_ok_center_wide_and_hud_text() {
    let src = format!(
        "{GAME}scene L {{\n  hud top 1\n  wait 1\n  center(\"{}\", 8)\n  text \"SCORE\" at (0, 0)\n  wait 9\n}}\nstart L\n",
        "y".repeat(25)
    );
    assert_eq!(queue(&src, 2), [(0, 0), (0, 0)]);
}

/// A `settile` on a `cell 16` map's last cell (column 15, row 15).
#[test]
#[ignore = "rv86b: sound — settile at a cell 16 map's right and bottom edge"]
fn rv86b_ok_settile_cell16_edge() {
    let row = ".".repeat(16);
    let rows = vec![row; 16].join("\n");
    let src = format!(
        "{GAME}map big cell 16 ram legend {{ '.': empty }} \"\"\"\n{rows}\n\"\"\"\n\
         scene L {{\n  map big\n  wait 1\n  settile(big, 15, 15, ts.wall)\n  wait 9\n}}\nstart L\n"
    );
    assert_eq!(queue(&src, 2), [(0, 0), (0, 0)]);
}

/// The camera through an `inout` argument is clamped like any write.
#[test]
#[ignore = "rv86b: sound — inout &camera is clamped"]
fn rv86b_ok_inout_camera_clamped() {
    let src = format!(
        "{GAME}proc shove(inout c: v2) {{\n  c.x = 300\n  c.y = -5\n}}\n\
         scene L {{\n  wait 1\n  shove(&camera)\n  wait 9\n}}\nstart L\n"
    );
    let r = go(&src, 2).unwrap();
    assert_eq!((r[1].camera.x, r[1].camera.y), (96 << 8, 0));
}

/// A `goto` in tick 0 flushes ticks 0 and 1; the new scene's tick 2 is
/// budgeted.
#[test]
#[ignore = "rv86b: sound — a goto in tick 0 flushes ticks 0 and 1 only"]
fn rv86b_ok_goto_in_tick_0() {
    let src = format!(
        "{GAME}scene A {{\n{}  goto B\n}}\nscene B allow tear {{\n{}  wait 1\n{}  wait 9\n}}\nstart A\n",
        texts(3, 60, 0),
        texts(3, 60, 0),
        texts(3, 60, 0),
    );
    assert_eq!(queue(&src, 3), [(0, 0), (0, 0), (65, 1)]);
}

/// A plain `goto` then, in the new scene's first tick, a seamless one:
/// that tick stays flushed, the next is budgeted.
#[test]
#[ignore = "rv86b: sound — plain goto then seamless goto in the first tick"]
fn rv86b_ok_plain_then_seamless() {
    let src = format!(
        "{GAME}scene A {{\n  wait 1\n  goto B\n}}\nscene B {{\n{}  goto C seamless\n}}\n\
         scene C allow tear {{\n  wait 1\n{}  wait 9\n}}\nstart A\n",
        texts(3, 60, 0),
        texts(3, 60, 0),
    );
    assert_eq!(queue(&src, 5), [(0, 0), (0, 0), (0, 0), (0, 0), (65, 1)]);
}
