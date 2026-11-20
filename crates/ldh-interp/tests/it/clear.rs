//! `clear(fixed)` and `clear(bg)` (rulings ▸ Eighty-eighth round 7 (c),
//! question 520 (c)): the fixed layer's declared rows, a `hud`'s, the
//! message box's and a second window segment's, each the screen's width,
//! and the background's whole hardware map, through the write queue as
//! any background write. Expected values are worked by hand on the `dmg`
//! profile (B = 170, E = 5, H = 8): a scene `allow tear` lets the drain
//! stop part way, so what is left after it shows each clear's charge.

use ldh_interp::{DebugCheck, RunError, TraceShape};
use ldh_ir::TraceRecord;

use crate::support::{input, parse_clean, run_shaped};
use crate::waits::passes;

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

/// A 150-glyph text (155) queued first in the tick: with H, 163 of B, so
/// no clear entry of 25 drains behind it and the backlog is the clear's.
fn long_text() -> String {
    long_text_at(0)
}

/// [`long_text`] from row `row`, on the background: 150 glyphs run on over
/// five rows (question 451 (c)), more than the fixed layer declares, which
/// shows only its declared rows and stops a draw on any other (leaf
/// o3jjsG); a write's charge is the same on either layer.
fn long_text_at(row: u8) -> String {
    format!("  text \"{}\" at (0, {row}) on bg\n", "x".repeat(150))
}

/// The shmup's PAUSE: a one-row top HUD and its overlay row, 2 × 25.
#[test]
fn clear_fixed_under_a_top_hud_is_its_row_and_the_overlay_row() {
    let src = format!(
        "{GAME}scene S allow tear {{\n  hud top 1 overlay 9\n  wait 1\n  text \"PAUSE\" at (7, 9) on fixed\n  wait 1\n{}  clear(fixed)\n  wait 9\n}}\nstart S\n",
        long_text()
    );
    assert_eq!(queue(&src, 3), [(0, 0), (0, 0), (50, 1)]);
}

/// A five-row message box is five rows, 5 × 25.
#[test]
fn clear_fixed_with_a_message_box_is_its_rows() {
    let src = format!(
        "{GAME}scene S allow tear {{\n  messages rows 5 at row 13\n  wait 1\n{}  clear(fixed)\n  wait 9\n}}\nstart S\n",
        long_text_at(13)
    );
    assert_eq!(queue(&src, 2), [(0, 0), (125, 1)]);
}

/// A bottom HUD of four rows, 4 × 25.
#[test]
fn clear_fixed_with_a_bottom_hud_is_its_rows() {
    let src = format!(
        "{GAME}scene S allow tear {{\n  hud bottom 4\n  wait 1\n{}  clear(fixed)\n  wait 9\n}}\nstart S\n",
        long_text_at(14)
    );
    assert_eq!(queue(&src, 2), [(0, 0), (100, 1)]);
}

/// `clear(bg)` is the whole hardware map, 32 × 37 + 8 = 1,192: the first
/// drain applies 8 + 4 × 37, the next ones 4 × 37 each, each a tear
/// (`tear` counts them).
#[test]
#[ignore = "f9OhQn: clear(bg) in a display-on tick is 1,284 queue bytes, past the 1,024-byte ring, so it stops as queue_full (question 812)"]
fn clear_bg_is_the_whole_hardware_map() {
    let src =
        format!("{GAME}scene S allow tear {{\n  wait 1\n  clear(bg)\n  wait 9\n}}\nstart S\n");
    assert_eq!(queue(&src, 3), [(0, 0), (1036, 1), (888, 2)]);
}

/// Outside `allow tear`, a cut or a scene start, the whole map tears the
/// tick: a debug check. Called from a proc, which the checker's budget
/// pass does not size, so the program checks clean.
#[test]
#[ignore = "f9OhQn: clear(bg) in a display-on tick is 1,284 queue bytes, past the 1,024-byte ring, so it stops as queue_full (question 812)"]
fn clear_bg_in_an_ordinary_tick_tears() {
    let src = format!(
        "{GAME}proc wipe() {{ clear(bg) }}\nscene S {{\n  wait 1\n  wipe()\n  wait 9\n}}\nstart S\n"
    );
    match shaped(&src, 3) {
        Err(RunError::Debug {
            tick: 1,
            check: DebugCheck::UnallowedTear,
        }) => {}
        other => panic!("expected the tear at tick 1, got {other:?}"),
    }
}

/// In the scene's first tick, behind its implicit cut, the clear lands at
/// once with the display off.
#[test]
fn clear_bg_in_the_first_tick_lands_at_once() {
    let src = format!("{GAME}scene S {{\n  clear(bg)\n  wait 9\n}}\nstart S\n");
    assert_eq!(queue(&src, 2), [(0, 0), (0, 0)]);
}

/// What was on the fixed layer's rows is blank after the clear lands.
#[test]
fn clear_fixed_blanks_the_hud() {
    passes(
        "scene S {\n  hud top 1\n  text \"SCORE\" at (0, 0) on fixed\n  wait 1\n  clear(fixed)\n  wait 9\n}\nstart S\n\
test T \"clear\" in S {\n  tick 1\n  expect shown(\"SCORE\")\n  tick 1\n  expect !shown(\"SCORE\")\n}\n",
    );
}

/// And the background's text is gone once its row lands.
#[test]
#[ignore = "f9OhQn: clear(bg) in a display-on tick is 1,284 queue bytes, past the 1,024-byte ring, so it stops as queue_full (question 812)"]
fn clear_bg_blanks_the_background() {
    passes(
        "scene S {\n  text \"HELLO\" at (0, 0) on bg\n  wait 1\n  allow tear {\n    clear(bg)\n  }\n  wait 20\n}\nstart S\n\
test T \"clear\" in S {\n  tick 1\n  expect shown(\"HELLO\")\n  tick 1\n  expect !shown(\"HELLO\")\n}\n",
    );
}
