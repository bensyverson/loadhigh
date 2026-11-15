//! A text whose glyphs the hardware's tile map has no cells for (leaf
//! I93ydn, open question 465): a debug check, as `settile` outside its
//! map is, since the ROM would write past the map into the next one or
//! out of video memory. Found by the pre-release fuzz campaign as
//! `center("PRESS A", 127)`. On `dmg` each hardware map is 32 × 32 cells,
//! the background the first and the fixed layer the second (question
//! 451 (c)); a text that runs past column 31 goes on into the next row,
//! as its bytes do. A negative cell cannot be written: a text's column and
//! row are `u8` (05 ▸ Text and font), so the checker refuses a negative one.
//!
//! The checker refuses the constant case, D-TEXT-OUTSIDE-MAP (rulings ▸
//! Eighty-eighth round 6), so each run here reaches its cell or its text
//! through a variable, or its width through a hole, which only the run
//! knows.

use ldh_interp::{DebugCheck, RunError};

use crate::support::{input, not_run, parse_clean, run};

const GAME: &str = "game G { target: dmg, edition: 1 }\n";

/// Values only the run knows.
const VARS: &str = "var c32: u8 = 32\nvar r32: u8 = 32\nvar r127: u8 = 127\nvar n: u8 = 5\n";

fn source(body: &str) -> String {
    format!("{GAME}{VARS}scene Room {{\n{body}  wait 3\n}}\nstart Room\n")
}

fn stop(body: &str) -> Result<(), RunError> {
    let src = source(body);
    let files = parse_clean("t.ldh", &src);
    run(&files, &input(2, &[])).map(|_| ())
}

fn outside(col: i64, row: i64, glyphs: u32) -> Result<(), RunError> {
    Err(RunError::Debug {
        tick: 0,
        check: DebugCheck::TextOutsideMap { col, row, glyphs },
    })
}

#[test]
fn the_fuzz_campaigns_center_on_row_127_stops_as_a_debug_check() {
    // Column (20 − 7) ÷ 2 = 6 (question 451 (d)).
    assert_eq!(stop("  center(\"PRESS A\", r127)\n"), outside(6, 127, 7));
}

/// The constant case is the checker's (question 465), never run.
#[test]
fn a_constant_text_outside_the_map_is_not_run() {
    for body in [
        "  center(\"PRESS A\", (127))\n",
        "  text \"HI\" at (0, 32)\n",
        "  text \"ABC\" at (30, 31)\n",
    ] {
        not_run(&parse_clean("t.ldh", &source(body)), "D-TEXT-OUTSIDE-MAP");
    }
}

#[test]
fn a_text_on_row_32_is_past_the_last_row() {
    assert_eq!(stop("  text \"HI\" at (0, r32)\n"), outside(0, 32, 2));
}

#[test]
fn a_text_on_column_32_is_past_the_last_column() {
    assert_eq!(stop("  text \"HI\" at (c32, 0)\n"), outside(32, 0, 2));
}

#[test]
fn a_text_that_runs_past_the_maps_last_cell_stops() {
    // Cells (30, 31) and (31, 31) are the background map's last two; a
    // third glyph would land in the fixed layer's map.
    assert_eq!(stop("  text \"AB{n}\" at (30, 31)\n"), outside(30, 31, 3));
}

/// The fixed layer's row 31 is past the screen, so no scene declares it,
/// and a scene with no fixed layer declares none: a text on fixed there is
/// D-FIXED-ROW-UNDECLARED at its constant row (leaf o3jjsG), and ran to
/// its map's last cell before.
#[test]
fn a_text_on_fixed_at_row_31_is_refused_by_its_row() {
    for body in [
        "  text \"AB{n}\" at (30, 31) on fixed\n",
        "  text \"AB\" at (30, 31) on fixed\n",
    ] {
        not_run(
            &parse_clean("t.ldh", &source(body)),
            "D-FIXED-ROW-UNDECLARED",
        );
    }
}

#[test]
fn a_text_that_ends_on_the_maps_last_cell_runs() {
    assert_eq!(stop("  text \"AB\" at (30, 31)\n"), Ok(()));
}

#[test]
fn a_text_past_column_31_goes_on_into_the_next_row() {
    assert_eq!(stop("  text \"ABCD\" at (30, 7)\n"), Ok(()));
}

#[test]
fn the_check_is_worded_with_the_text_and_its_cell() {
    let e = stop("  text \"HI\" at (0, r32)\n").unwrap_err();
    assert_eq!(
        e.to_string(),
        "a debug check fired in tick 0: a text of 2 glyphs from cell (0, 32) runs outside the hardware's tile map"
    );
    assert_eq!(
        e.debug_check().map(DebugCheck::name),
        Some("text_outside_map")
    );
}
