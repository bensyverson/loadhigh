//! The fixed layer shows only its declared rows (rulings ▸ Ninety-second
//! round 6, question 579 (b)): a draw on the fixed layer outside every row
//! the scene declares, which the checker cannot judge (a row known at run
//! time, a proc's included, a `menu targets`), stops the run with the debug check
//! `fixed_row_undeclared` (draw.rs ▸ queue_text), at every row it reaches,
//! in any scene, one with no fixed layer declaring none (leaf o3jjsG): a
//! `text`, a `menu` and a `say` alike.

use ldh_interp::{DebugCheck, RunError, TraceShape};

use crate::support::{input, not_run, parse_clean, run_shaped};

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

/// A proc's text above a bottom HUD, where only the HUD's rows show, at a
/// row its caller passes, which the checker cannot see (at a constant row
/// the checker refuses it since leaf WnX6Em).
#[test]
fn a_procs_text_above_a_bottom_hud_stops() {
    stops_at(
        "proc banner(r: u8) { text \"X\" at (0, r) on fixed }\nscene S {\n  hud bottom 2\n  banner(3)\n  wait 9\n}\nstart S\n",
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

/// A scene with no fixed layer declares no rows: a proc's text written
/// `on fixed` there never shows. It stopped here (leaf o3jjsG) until the
/// checker judged a proc by the scenes that call it (leaf WnX6Em), which
/// refuses it at any row, so the interpreter never runs it.
#[test]
fn a_procs_text_on_fixed_in_a_scene_with_no_fixed_layer_is_refused() {
    for row in ["3", "r"] {
        let src = format!(
            "proc banner(r: u8) {{ text \"X\" at (0, {row}) on fixed }}\nscene S {{\n  banner(3)\n  wait 9\n}}\nstart S\n"
        );
        not_run(&parse_clean("t.ldh", &src), "D-FIXED-ROW-UNDECLARED");
    }
}

/// A text runs on from the map's last column into the next row (question
/// 451 (c)): judged at every row it reaches, it stops at the first
/// undeclared one.
#[test]
fn a_text_running_on_into_an_undeclared_row_stops() {
    stops_at(
        "scene S {\n  hud top 2\n  c: u8 = 28\n  text \"ABCDEFGH\" at (c, 1)\n  wait 9\n}\nstart S\n",
        2,
    );
}

/// Running on into a declared row runs on.
#[test]
fn a_text_running_on_into_a_declared_row_runs() {
    let src = "scene S {\n  hud bottom 2\n  c: u8 = 28\n  text \"ABCDEFGH\" at (c, 16)\n  wait 9\n}\nstart S\n";
    assert_eq!(stops(src, 3), Ok(()));
}
