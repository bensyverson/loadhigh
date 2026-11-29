//! A say's or menu's share of a tick's write budget counts each queue
//! entry as ldh-target's `shape` makes it (04 §7's drain model: B and E
//! are behavior): a write that crosses a 256-byte page of the map is two
//! entries, charged E each, so the share holds it only when both fit, and
//! the tick's group never tears (leaf sxXUCw; say.rs ▸ Share).

use ldh_interp::{DebugCheck, RunError};
use ldh_ir::{Button, TraceRecord};

use crate::support::{check, input, not_run, parse_clean, run};

const HEAD: &str = "game T { target: dmg, edition: 1 }\n";

fn outcome(src: &str, ticks: u32, keys: &[(u32, &[Button])]) -> Result<Vec<TraceRecord>, RunError> {
    let files = parse_clean("t.ldh", &format!("{HEAD}{src}"));
    run(&files, &input(ticks, keys))
}

/// [`outcome`] on a program the checker refuses (D-CHOICE-TOO-WIDE, a
/// choice row past the box's 18 columns): its verdict is forced to
/// Accepted, so the interpreter's share, tearing and run-on guards stay
/// tested (project/gotchas.md ▸ an executor guard the checker pre-empts).
fn forced(src: &str, ticks: u32, keys: &[(u32, &[Button])]) -> Result<Vec<TraceRecord>, RunError> {
    let files = parse_clean("t.ldh", &format!("{HEAD}{src}"));
    not_run(&files, "D-CHOICE-TOO-WIDE");
    let mut checked = check(&files);
    checked.typed.verdict = ldh_ir::ast::Verdict::Accepted;
    ldh_interp::trace(&checked, &input(ticks, keys))
}

fn var(r: &[TraceRecord], name: &str) -> i64 {
    r.last().expect("a record").vars[name]
}

/// A press of A in each of ticks 10, 20 and 30.
const PRESSES: &[(u32, &[Button])] = &[
    (10, &[Button::A]),
    (11, &[]),
    (20, &[Button::A]),
    (21, &[]),
    (30, &[Button::A]),
    (31, &[]),
];

/// The message box's last row is 13 and a bottom HUD declares rows 14 to
/// 17, so a choice row of 150 glyphs (1 + 74 + 1 + 1 + 73) runs on from
/// (1, 13) to row 17 and crosses the page at row 16 ($9E00): two entries,
/// 150 + 2E. In the tick that types "HI"'s last letter (1 + E queued) the
/// share has B − H − 6 = 156 left, which holds 150 + E but not 150 + 2E,
/// so the row waits for the next tick, written alone; counted as one
/// entry it was written there and the group, 8 + 6 + 160 = 174 > B, tore.
#[test]
fn a_dialog_choice_row_crossing_a_page_does_not_tear() {
    let a = "A".repeat(74);
    let b = "B".repeat(73);
    let src = format!(
        "var picked: u8 = 0\nscene S {{\n  hud bottom 4\n  messages rows 4 at row 10\n  let c = await dialog \"HI\" choice [\"{a}\", \"{b}\"]\n  match c {{\n    .Pick(i) => {{ picked = i + 1 }}\n    .Back => {{ picked = 50 }}\n  }}\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let r = forced(&src, 35, PRESSES).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(var(&r, "picked"), 1);
}

/// A menu's first drawing keeps to the same share: after a 111-glyph text
/// (116 charged) the share has 46 left, and the menu's item, 41 glyphs at
/// (0, 7) on the background, crosses the page at row 8 ($9900): 41 + 2E =
/// 51 does not fit, so it waits for the next tick; counted as one entry
/// (46) it was written, and the group, 8 + 116 + 51 = 175 > B, tore.
#[test]
fn a_menu_item_crossing_a_page_does_not_tear() {
    let long = "T".repeat(111);
    let item = "M".repeat(40);
    let src = format!(
        "var picked: u8 = 0\nscene S {{\n  wait 1\n  text \"{long}\" at (0, 0)\n  let c = await menu [\"{item}\"] at (0, 7)\n  match c {{\n    .Pick(i) => {{ picked = i + 1 }}\n    .Back => {{ picked = 50 }}\n  }}\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let r = outcome(&src, 15, PRESSES).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(var(&r, "picked"), 1);
}

/// A choice row the share holds but its row does not runs on past the
/// box's last row, 17, into row 18, which no scene declares, and stops
/// there (the run-on rule, leaf o3jjsG). One the share never holds goes
/// in alone and is judged the same way (rv109_probes ▸ F1).
#[test]
fn a_dialog_choice_row_running_on_past_the_box_stops() {
    let a = "A".repeat(20);
    let src = format!(
        "scene S {{\n  messages rows 4 at row 14\n  let c = await dialog \"HI\" choice [\"{a}\", \"{a}\"]\n  loop {{ yield }}\n}}\nstart S\n"
    );
    match forced(&src, 10, &[]) {
        Err(RunError::Debug {
            check: DebugCheck::FixedRowUndeclared { row: 18 },
            ..
        }) => {}
        other => panic!("expected fixed_row_undeclared at row 18, got {other:?}"),
    }
}

/// The control: within one page the same count holds the row whole (a row
/// of 150 glyphs from (1, 11), rows 11 to 15, ends at $9DF7), so it is
/// written in the tick of the last letter and A picks.
#[test]
fn a_dialog_choice_row_within_a_page_is_written_at_once() {
    let a = "A".repeat(74);
    let b = "B".repeat(73);
    let src = format!(
        "var picked: u8 = 0\nscene S {{\n  hud top 1 overlay 12..16\n  messages rows 4 at row 8\n  let c = await dialog \"HI\" choice [\"{a}\", \"{b}\"]\n  match c {{\n    .Pick(i) => {{ picked = i + 1 }}\n    .Back => {{ picked = 50 }}\n  }}\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let r = forced(&src, 35, PRESSES).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(var(&r, "picked"), 1);
}
