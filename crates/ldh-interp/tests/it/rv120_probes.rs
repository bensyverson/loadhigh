//! Review rv120's probes of 84c65e0a (the text stop at the map's cells)
//! and 2881da7a (the say and menu share charged by shaped entries).

use ldh_interp::{DebugCheck, RunError, TraceShape};
use ldh_ir::{Button, TraceRecord};

use crate::support::{input, parse_clean, run, run_shaped};

const GAME: &str = "game G { target: dmg, edition: 1 }\n";

fn outcome(src: &str, ticks: u32, keys: &[(u32, &[Button])]) -> Result<Vec<TraceRecord>, RunError> {
    let files = parse_clean("t.ldh", &format!("{GAME}{src}"));
    run(&files, &input(ticks, keys))
}

/// A press of A in ticks 2 and 4 (a press before the menu's rows land is
/// not seen): a menu drawn in tick 1 picks in tick 2, one drawn in tick 2
/// in tick 4.
const PRESSES: &[(u32, &[Button])] = &[(2, &[Button::A]), (3, &[]), (4, &[Button::A]), (5, &[])];

/// The tick in which `picked` first reads 1.
fn picked_at(src: &str) -> usize {
    let r = outcome(src, 14, PRESSES).unwrap_or_else(|e| panic!("{e:?}"));
    r.iter()
        .position(|t| t.vars["picked"] == 1)
        .unwrap_or_else(|| panic!("never picked"))
}

/// A 111-glyph text (116 charged) leaves the menu's first drawing a share
/// of 170 − 8 − 116 = 46; its item, cursor and 40 glyphs, is 41 glyphs
/// from (`col`, `row`) on the background.
fn menu_after_text(col: u32, row: u32) -> String {
    let long = "T".repeat(111);
    let item = "M".repeat(40);
    format!(
        "var picked: u8 = 0\nscene S {{\n  wait 1\n  text \"{long}\" at (0, 0)\n  let c = await menu [\"{item}\"] at ({col}, {row})\n  match c {{\n    .Pick(i) => {{ picked = i + 1 }}\n    .Back => {{ picked = 50 }}\n  }}\n  loop {{ yield }}\n}}\nstart S\n"
    )
}

/// A write ending exactly at a page's last byte is one entry: 41 glyphs
/// from (23, 6) end at (31, 7), $98FF, charged 41 + E = 46, which the
/// share holds; one cell further left, from (22, 6), it crosses into row
/// 8 ($9900), two entries, 51, and waits a tick. And one starting at a
/// page's first byte, (0, 8), is one entry too.
#[test]
fn rv120_a_write_ending_or_starting_at_a_page_boundary_is_one_entry() {
    let ends = picked_at(&menu_after_text(23, 6));
    let crosses = picked_at(&menu_after_text(24, 6));
    let starts = picked_at(&menu_after_text(0, 8));
    assert!(crosses > ends, "ends {ends}, crosses {crosses}");
    assert_eq!(starts, ends, "starts {starts}, ends {ends}");
}

/// A backlog left by an `allow tear { }` block is no part of the next
/// tick's group, so the say's share (B − H less the open group) does not
/// see it: the say's group starts behind the backlog and stops inside,
/// a tear its scene does not allow. Rows 0 to 3 and 8 to 11 of the
/// background are 128 + 129 glyphs, 133 + 134 charged: the first drain
/// applies 8 + 133 and leaves 134 waiting; the next tick's say (rows
/// cleared 25 each) gets 36 of that drain, its header and one row.
#[test]
#[ignore = "rv120 red probe (suspected, a design gap): the say's share sees the open group, not the backlog, so its group tears behind an opted-in backlog (question 453 (a) counts that tear)"]
fn rv120_a_say_behind_a_backlog_does_not_tear() {
    let a = "A".repeat(128);
    let b = "B".repeat(129);
    let src = format!(
        "scene S {{\n  messages rows 4 at row 14\n  wait 1\n  allow tear {{\n    text \"{a}\" at (0, 0) on bg\n    text \"{b}\" at (0, 8) on bg\n  }}\n  wait 1\n  await say \"HELLO THERE\" speed max\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let r = outcome(&src, 8, &[]);
    assert!(r.is_ok(), "{:?}", r.err());
}

fn chain(n: usize) -> String {
    let mut body = String::from("  a[0] = \"x\"\n");
    for i in 1..n {
        body.push_str(&format!("  a[{i}] = \"{{a[{0}]}}{{a[{0}]}}\"\n", i - 1));
    }
    body
}

/// `a[k]` holds 2^k glyphs.
fn texts(settings: &str, body: &str) -> String {
    format!(
        "var a: text[12]\nscene S {{\n{settings}{}{body}  wait 9\n}}\nstart S\n",
        chain(12)
    )
}

fn stop(src: &str) -> Result<(), RunError> {
    outcome(src, 4, &[]).map(|_| ())
}

/// A text of 128 glyphs from (0, 28) ends exactly at the map's last cell
/// and runs; from (1, 28) it is one past, TextOutsideMap with its count.
/// (Leaf xYDHN2: this drew 512 glyphs from row 16, past question 862
/// (b)'s 128.)
#[test]
fn rv120_a_text_ending_at_the_maps_last_cell_runs() {
    assert_eq!(stop(&texts("", "  text a[7] at (0, 28)\n")), Ok(()));
    match stop(&texts("", "  text a[7] at (1, 28)\n")) {
        Err(RunError::Debug {
            check: DebugCheck::TextOutsideMap { glyphs: 128, .. },
            ..
        }) => {}
        other => panic!("{other:?}"),
    }
}

/// A text of 1,024 glyphs through holes of several levels is shown whole:
/// the render's stop does not fire a glyph early when the 1,024th glyph is
/// a hole's last, so the text stops with `text_too_long` for its 1,024
/// glyphs (leaf xYDHN2, question 862 (b); this asserted that it ran), and
/// one of 128 through holes runs.
#[test]
fn rv120_a_template_of_exactly_the_maps_cells_through_holes_runs() {
    assert_eq!(
        stop(&texts(
            "",
            "  text \"{a[9]}{a[8]}{a[7]}{a[7]}\" at (0, 0)\n"
        )),
        Err(RunError::Debug {
            tick: 0,
            check: DebugCheck::DrawnTooLong {
                glyphs: 1024,
                limit: 128
            }
        })
    );
    assert_eq!(
        stop(&texts(
            "",
            "  text \"{a[6]}{a[5]}{a[4]}{a[4]}\" at (0, 0)\n"
        )),
        Ok(())
    );
}

/// A centered text of exactly 1,024 glyphs at row 0 stops with
/// `text_too_long` (leaf xYDHN2, question 862 (b); this asserted that it
/// fit from column 0); one of 128 glyphs runs.
#[test]
fn rv120_a_centered_text_of_exactly_the_maps_cells_runs() {
    assert_eq!(
        stop(&texts("", "  center(a[10], 0)\n")),
        Err(RunError::Debug {
            tick: 0,
            check: DebugCheck::DrawnTooLong {
                glyphs: 1024,
                limit: 128
            }
        })
    );
    assert_eq!(stop(&texts("", "  center(a[7], 0)\n")), Ok(()));
}

/// On a scene's fixed layer, a text past the map's cells stops as
/// `fixed_row_undeclared` (the row check runs first), not as
/// `text_outside_map`, which Revision 281 names for every text drawn
/// whole. Recorded as the order both checks already had.
#[test]
fn rv120_a_text_past_the_maps_cells_on_the_fixed_layer_names_its_row() {
    match stop(&texts(
        "  messages rows 4 at row 14\n",
        "  text a[11] at (0, 14)\n",
    )) {
        Err(RunError::Debug {
            check: DebugCheck::FixedRowUndeclared { row: 18 },
            ..
        }) => {}
        other => panic!("{other:?}"),
    }
}

/// A text past the map's cells with a named glyph (which no run without
/// `display` draws, so such a text goes unqueued) stopped or went on by
/// where the named glyph sat: after glyph 1,025 it was never rendered, so
/// the run stopped as `text_outside_map`; before it, the text was unqueued
/// and the run went on. Both stop now: a piece the renderer does not draw
/// yet is passed over only once the text's other glyphs are known to fit.
#[test]
fn rv120_an_undrawn_glyph_does_not_decide_whether_a_long_text_stops() {
    let after = stop(&texts("", "  text \"{a[10]}{a[0]}\\g{heart}\" at (0, 0)\n"));
    let before = stop(&texts("", "  text \"\\g{heart}{a[10]}!\" at (0, 0)\n"));
    assert_eq!(
        after.is_ok(),
        before.is_ok(),
        "after: {after:?}, before: {before:?}"
    );
    assert!(past_map(&before), "{before:?}");
}

/// Whether `r` stopped as `text_outside_map` past the map's cells.
fn past_map(r: &Result<(), RunError>) -> bool {
    matches!(
        r,
        Err(RunError::Debug {
            check: DebugCheck::TextPastMap { .. },
            ..
        })
    )
}

/// The same text in a run whose record carries `display` stops in both
/// orders, and now under one stop, `text_outside_map`: this accepted any
/// stop, and the named glyph's unsupported stop came first when it led
/// the text (review rv120 F1).
#[test]
fn rv120_with_display_both_orders_stop() {
    let shape = TraceShape {
        display: true,
        ..TraceShape::default()
    };
    for body in [
        "  text \"{a[10]}{a[0]}\\g{heart}\" at (0, 0)\n",
        "  text \"\\g{heart}{a[10]}!\" at (0, 0)\n",
    ] {
        let files = parse_clean("t.ldh", &format!("{GAME}{}", texts("", body)));
        let r = run_shaped(&files, &input(4, &[]), shape.clone()).map(|_| ());
        assert!(past_map(&r), "{body}: {r:?}");
    }
}
