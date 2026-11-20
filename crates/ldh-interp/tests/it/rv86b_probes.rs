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
/// backlog B's group tears; the interpreter stopped with UnallowedTear.
///
/// (Leaf 3677ry: this asserted `q[2].1 == 0`, which no fix could meet:
/// `display.tear` is a running count, and A's own allowed tear in tick 1
/// counts 1. What 04 asks is that B's first tick adds none.)
#[test]
fn rv86b_f1_seamless_first_tick_group_counts_no_tear() {
    let src = format!(
        "{GAME}scene A allow tear {{\n  wait 1\n{}  goto B seamless\n}}\n\
         scene B {{\n{}  wait 9\n}}\nstart A\n",
        texts(3, 60, 0),
        texts(2, 60, 10),
    );
    let q = queue(&src, 4);
    assert_eq!(q[1].1, 1, "A's own tear, allowed: {q:?}");
    assert_eq!(q[2].1, 1, "B's first tick counts no tear: {q:?}");
}

/// F1, the same in a scene that allows tear: the interpreter counts the
/// tear 04 says is not counted, so the compared `display.tear` would differ
/// from a ROM built to 04 (view.rs's own test a_seamless_goto_keeps_the_budget
/// asserts the tear).
#[test]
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
/// display off (the start scene's tick 0) was applied unbudgeted. No text
/// can be charged past B now: past 128 glyphs it stops with
/// `text_too_long` (leaf xYDHN2, question 862 (b); this asserted that a
/// 170-glyph text ran).
#[test]
fn rv86b_f2_long_text_at_tick_0_is_flushed_not_refused() {
    let src = format!(
        "{GAME}scene Level {{\n{}  wait 9\n}}\nstart Level\n",
        texts(1, 170, 0)
    );
    let r = go(&src, 2);
    assert!(
        matches!(
            r,
            Err(ldh_interp::RunError::Debug {
                check: ldh_interp::DebugCheck::DrawnTooLong { glyphs: 170, .. },
                ..
            })
        ),
        "{r:?}"
    );
}

/// F2, in the `goto` tick: as above, now `text_too_long` (leaf xYDHN2).
#[test]
fn rv86b_f2_long_text_in_the_goto_tick() {
    let src = format!(
        "{GAME}scene A {{\n  wait 1\n{}  goto B\n}}\nscene B {{\n  wait 9\n}}\nstart A\n",
        texts(1, 170, 0)
    );
    let r = go(&src, 3);
    assert!(
        matches!(
            r,
            Err(ldh_interp::RunError::Debug {
                check: ldh_interp::DebugCheck::DrawnTooLong { glyphs: 170, .. },
                ..
            })
        ),
        "{r:?}"
    );
}

/// F1, the map draw: 04 Revision 24 ▸ The order queues a seamless scene's
/// map draw whole in its first tick (18 rows of 20 cells, about 450 with
/// headers), draining over about three ticks. The interpreter queues
/// nothing for it, so its `display.backlog.visible` reads 0 where the ROM's
/// would not.
#[test]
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
///
/// (Leaf 3677ry: this asserted the run's error, 04 §7's letter, to show
/// the difference; the fix is 453 (a)'s wording, since the interpreter
/// agrees with the ROM, which never tears here. It now asserts that
/// agreement: H drains alone in tick 1, the entry in tick 2.)
///
/// (Leaf xYDHN2: no text makes such a group now, since 128 glyphs and H
/// are within B; a 160-glyph text stops with `text_too_long`, question 862
/// (b).)
#[test]
fn rv86b_f3_one_entry_group_over_b() {
    let src = format!(
        "{GAME}scene L {{\n  wait 1\n{}  wait 9\n}}\nstart L\n",
        texts(1, 160, 0)
    );
    let r = go(&src, 3);
    assert!(
        matches!(
            r,
            Err(ldh_interp::RunError::Debug {
                check: ldh_interp::DebugCheck::DrawnTooLong { glyphs: 160, .. },
                ..
            })
        ),
        "{r:?}"
    );
}

/// An entry charged exactly B: no text is one now, since past 128 glyphs
/// it stops with `text_too_long` (leaf xYDHN2, question 862 (b); this
/// asserted that the header drained alone, then the entry).
#[test]
fn rv86b_ok_entry_exactly_b() {
    let src = format!(
        "{GAME}scene L {{\n  wait 1\n{}  wait 9\n}}\nstart L\n",
        texts(1, 165, 0)
    );
    let r = go(&src, 3);
    assert!(
        matches!(
            r,
            Err(ldh_interp::RunError::Debug {
                check: ldh_interp::DebugCheck::DrawnTooLong { glyphs: 165, .. },
                ..
            })
        ),
        "{r:?}"
    );
}

/// A group charged exactly B drains in one tick: H 8 and texts of 128
/// and 24 glyphs, 133 and 29 (leaf xYDHN2: one text of 157 glyphs, past
/// question 862 (b)'s 128).
#[test]
fn rv86b_ok_group_exactly_b() {
    let src = format!(
        "{GAME}scene L {{\n  wait 1\n{}{}  wait 9\n}}\nstart L\n",
        texts(1, 128, 0),
        texts(1, 24, 6)
    );
    assert_eq!(queue(&src, 2), [(0, 0), (0, 0)]);
}

/// `center` of a text wider than the screen, and text in a hud scene.
#[test]
fn rv86b_ok_center_wide_and_hud_text() {
    let src = format!(
        "{GAME}scene L {{\n  hud top 1\n  wait 1\n  center(\"{}\", 8)\n  text \"SCORE\" at (0, 0)\n  wait 9\n}}\nstart L\n",
        "y".repeat(25)
    );
    assert_eq!(queue(&src, 2), [(0, 0), (0, 0)]);
}

/// A `settile` on a `cell 16` map's last cell (column 15, row 15).
#[test]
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
///
/// (Leaf 3677ry: this expected `(0, 0)` in tick 3 and `(65, 1)` in tick 4,
/// before the seamless map draw was queued. C has no map, so its first
/// tick, 3, queues the hardware map's clear, 8 + 32 × 37, of which 156
/// drains; tick 4 drains 148 more and queues C's three texts (8 + 195)
/// behind it, not started, so no tear. Leaf iceFHK: question 456 (b) was
/// ruled, a scene with no map draws nothing, so tick 3 queues nothing and
/// tick 4's three texts tear inside C's `allow tear`, as before 3677ry.)
#[test]
fn rv86b_ok_plain_then_seamless() {
    let src = format!(
        "{GAME}scene A {{\n  wait 1\n  goto B\n}}\nscene B {{\n{}  goto C seamless\n}}\n\
         scene C allow tear {{\n  wait 1\n{}  wait 9\n}}\nstart A\n",
        texts(3, 60, 0),
        texts(3, 60, 0),
    );
    assert_eq!(queue(&src, 5), [(0, 0), (0, 0), (0, 0), (0, 0), (65, 1)]);
}
