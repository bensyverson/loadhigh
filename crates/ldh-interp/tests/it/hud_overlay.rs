//! A top HUD's overlay (rulings ▸ Eighty-ninth round 1, question 570 (c)):
//! the rows `hud top 1 overlay 9` declares are the fixed layer's, so the
//! framebuffer and `shown` read them from the second map, `clear(fixed)`
//! clears them, and a text the checker cannot judge (in a proc, or at a
//! row known at run time) that draws on the fixed layer below the HUD
//! outside them stops the run with the debug check `fixed_row_undeclared`.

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

/// Texts of 128 and 17 glyphs (133 and 22) queued first in the tick, so
/// that no clear entry of 25 drains behind them and the backlog is the
/// clear's (leaf xYDHN2: one text of 150 glyphs, past question 862 (b)'s
/// 128). On the background: they run on over five rows (question 451
/// (c)), more than the fixed layer declares (leaf o3jjsG); a write's charge
/// is the same on either layer.
fn long_text() -> String {
    format!(
        "  text \"{}\" at (0, 0) on bg\n  text \"{}\" at (0, 4) on bg\n",
        "x".repeat(128),
        "x".repeat(17)
    )
}

/// The declared rows are cleared, drawn on or not: the HUD's and three
/// overlay rows, 4 × 25.
#[test]
fn clear_fixed_clears_the_declared_overlay_rows() {
    let src = format!(
        "{GAME}scene S allow tear {{\n  hud top 1 overlay 9..12\n  wait 1\n{}  clear(fixed)\n  wait 9\n}}\nstart S\n",
        long_text()
    );
    assert_eq!(queue(&src, 2), [(0, 0), (100, 1)]);
}

/// The overlay row shows the fixed layer, so `shown` finds its text.
#[test]
fn an_overlay_rows_text_is_shown() {
    passes(
        "scene S {\n  hud top 1 overlay 9\n  text \"PAUSE\" at (7, 9) on fixed\n  wait 9\n}\nstart S\n\
test T \"overlay\" in S {\n  tick 1\n  expect shown(\"PAUSE\")\n}\n",
    );
}

/// A row below the HUD and outside the overlay shows the background, not
/// the fixed layer's cell at it.
#[test]
fn a_row_outside_the_overlay_shows_the_background() {
    passes(
        "proc stray() { text \"STRAY\" at (0, 9) on bg }\nscene S {\n  hud top 1 overlay 12\n  stray()\n  wait 9\n}\nstart S\n\
test T \"bg\" in S {\n  tick 1\n  expect shown(\"STRAY\")\n}\n",
    );
}

fn stops(src: &str) -> Result<(), RunError> {
    shaped(src, 3).map(|_| ())
}

/// A proc's text on the fixed layer below the HUD, outside the overlay,
/// at a row its caller passes: the checker cannot see the row (at a
/// constant one it refuses the text since leaf WnX6Em), so the run stops.
#[test]
fn a_procs_text_below_the_hud_stops_the_run() {
    let src = format!(
        "{GAME}proc banner(r: u8) {{ text \"PAUSE\" at (7, r) on fixed }}\nscene S {{\n  hud top 1\n  banner(9)\n  wait 9\n}}\nstart S\n"
    );
    match stops(&src) {
        Err(RunError::Debug {
            check: DebugCheck::FixedRowUndeclared { row: 9 },
            ..
        }) => {}
        other => panic!("expected fixed_row_undeclared, got {other:?}"),
    }
}

/// A text with no `on` draws on the fixed layer in a scene with a `hud`,
/// and a row known at run time is checked as it runs.
#[test]
fn a_default_layer_text_at_a_run_time_row_stops_the_run() {
    let src = format!(
        "{GAME}scene S {{\n  hud top 2\n  r: u8 = 11\n  text \"X\" at (0, r)\n  wait 9\n}}\nstart S\n"
    );
    match stops(&src) {
        Err(RunError::Debug {
            check: DebugCheck::FixedRowUndeclared { row: 11 },
            ..
        }) => {}
        other => panic!("expected fixed_row_undeclared, got {other:?}"),
    }
}

/// In the overlay, in the HUD, or on the background, the run goes on.
#[test]
fn a_text_in_a_declared_row_or_on_bg_runs() {
    for body in [
        "  banner(9)\n",
        "  banner(0)\n",
        "  text \"X\" at (0, r)\n",
        "  text \"X\" at (0, r + 1) on bg\n",
    ] {
        let src = format!(
            "{GAME}proc banner(row: u8) {{ text \"P\" at (0, row) on fixed }}\nscene S {{\n  hud top 1 overlay 9..11\n  r: u8 = 10\n{body}  wait 9\n}}\nstart S\n"
        );
        assert_eq!(stops(&src), Ok(()), "{body}");
    }
}

/// Review rv106 F2, restated for the declaration: the checker and the
/// interpreter count the same rows. Five overlay rows and the HUD,
/// 6 × 25 + 8 = 158, fit B, so the checker accepts the clear and the run does
/// not tear, its texts at rows folded (`r + 0`) or named (`let R3`).
#[test]
fn clear_fixed_rows_agree_with_the_checker_for_folded_and_named_rows() {
    let head: String = (3..8).map(|r| format!("let R{r}: u8 = {r}\n")).collect();
    for row in [|r: u8| format!("{r} + 0"), |r: u8| format!("R{r}")] {
        let texts: String = (3..8)
            .map(|r| format!("  text \"P\" at (0, {}) on fixed\n", row(r)))
            .collect();
        let src = format!(
            "{GAME}{head}scene S {{\n  hud top 1 overlay 3..8\n{texts}  wait 1\n  clear(fixed)\n  wait 9\n}}\nstart S\n"
        );
        let got = shaped(&src, 3);
        assert!(
            got.is_ok(),
            "the checker passed it, and the run gave {got:?}"
        );
    }
}
