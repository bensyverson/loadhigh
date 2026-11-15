//! The fixed layer shows only its declared rows (rulings ▸ Ninety-second
//! round 6, question 579 (b)): a draw on the fixed layer outside every row
//! the scene declares, which the checker cannot judge (a proc's, a row
//! known at run time, a `menu targets`), stops the run with the debug check
//! `fixed_row_undeclared` (draw.rs ▸ queue_text), in any scene with a
//! fixed layer, a `text`, a `menu` and a `say` alike.

use ldh_interp::{DebugCheck, RunError, TraceShape};

use crate::support::{input, parse_clean, run_shaped};

fn stops(src: &str, ticks: u32) -> Result<(), RunError> {
    let files = parse_clean("t.ldh", src);
    let shape = TraceShape {
        display: true,
        ..TraceShape::default()
    };
    run_shaped(&files, &input(ticks, &[]), shape).map(|_| ())
}

fn stops_at(src: &str, row: i64) {
    match stops(src, 3) {
        Err(RunError::Debug {
            check: DebugCheck::FixedRowUndeclared { row: r },
            ..
        }) if r == row => {}
        other => panic!("expected fixed_row_undeclared at row {row}, got {other:?}\n{src}"),
    }
}

/// A proc's text above a bottom HUD, where only the HUD's rows show.
#[test]
fn a_procs_text_above_a_bottom_hud_stops() {
    stops_at(
        "proc banner() { text \"X\" at (0, 3) on fixed }\nscene S {\n  hud bottom 2\n  banner()\n  wait 9\n}\nstart S\n",
        3,
    );
}

/// A text with no `on` beside a message box draws on the fixed layer; at
/// a row known at run time outside the box it stops.
#[test]
fn a_text_outside_a_message_box_at_a_run_time_row_stops() {
    stops_at(
        "scene S {\n  messages rows 4 at row 14\n  r: u8 = 9\n  text \"X\" at (0, r)\n  wait 9\n}\nstart S\n",
        9,
    );
}

/// A menu draws on the fixed layer in a scene with a `hud` (menu.rs), so
/// below a top HUD at a run-time row it stops as a text would.
#[test]
fn a_menu_below_a_top_hud_at_a_run_time_row_stops() {
    stops_at(
        "scene S {\n  hud top 1\n  r: u8 = 9\n  let c = await menu [\"A\", \"B\"] at (0, r)\n  wait 9\n}\nstart S\n",
        9,
    );
}

/// A targets menu with no `at` and no box draws from (0, 0), an item a
/// row: its second living name, below a one-row HUD, stops.
#[test]
fn a_targets_menus_second_row_below_a_top_hud_stops() {
    stops_at(
        "record Foe { name: text, hp: u8 }\nvar foes: Foe[2] = [Foe(name: \"A\", hp: 1), Foe(name: \"B\", hp: 1)]\n\
scene S {\n  hud top 1\n  let t = await menu targets foes\n  wait 9\n}\nstart S\n",
        1,
    );
}

/// A say, a menu in the box, and a text in a declared row run on.
#[test]
fn draws_in_declared_rows_run() {
    for body in [
        "  await say \"HELLO\" speed max\n",
        "  let c = await menu [\"A\", \"B\"]\n",
        "  text \"X\" at (0, r)\n",
    ] {
        let src = format!(
            "scene S {{\n  hud top 1\n  messages rows 4 at row 14\n  r: u8 = 15\n{body}  wait 9\n}}\nstart S\n"
        );
        assert_eq!(stops(&src, 3), Ok(()), "{body}");
    }
}
