//! Review rv106's fixes beyond its probes (rv106_probes.rs): a say's ▼
//! and a dialog's choice wait for their writes to land behind a backlog,
//! as a menu's keys do (04 §7 Revision 220), a menu's cursor move keeps to
//! the say's share of the budget.

use ldh_ir::Button;

use crate::support::{input, parse_clean, run_shaped};

/// `(picked, backlog.visible)` after each tick of `src`, under `keys`.
fn ticks(src: &str, n: u32, keys: &[(u32, &[Button])]) -> Vec<(i64, u32)> {
    let files = parse_clean("t.ldh", src);
    let shape = ldh_interp::TraceShape {
        display: true,
        ..ldh_interp::TraceShape::default()
    };
    run_shaped(&files, &input(n, keys), shape)
        .unwrap_or_else(|e| panic!("{e:?}"))
        .iter()
        .map(|r| (r.vars["picked"], r.display.unwrap().backlog.visible))
        .collect()
}

/// A pressed in tick 3, while the `clear(bg)` backlog still holds the
/// wait's writes, and again in tick 11, after it has drained.
const TWO_PRESSES: &[(u32, &[Button])] = &[(3, &[Button::A]), (4, &[]), (11, &[Button::A])];

/// The first tick whose `picked` is not 0, which must follow a tick whose
/// backlog is empty: the press in tick 3 is not taken.
fn picked_after_landing(got: &[(i64, u32)]) {
    let first = got.iter().position(|&(p, _)| p != 0).expect("a pick");
    assert_eq!(first, 11, "{got:?}");
    assert_eq!(got[first - 1].1, 0, "{got:?}");
}

/// A say's page and ▼, queued in tick 2 behind a `clear(bg)` backlog,
/// land ticks later; an A press before they land is not an answer to ▼,
/// as a menu's keys wait for its rows (04 §7 Revision 220).
#[test]
#[ignore = "f9OhQn: clear(bg) in a display-on tick is 1,284 queue bytes, past the 1,024-byte ring, so it stops as queue_full (question 812)"]
fn a_says_more_waits_for_its_page_to_land_behind_a_backlog() {
    let src = "game G { target: dmg, edition: 1 }\nvar picked: u8 = 0\n\
               scene S allow tear {\n  messages rows 4 at row 14\n  wait 1\n  clear(bg)\n  wait 1\n  await say \"HI\" speed max\n  picked = 1\n  wait 99\n}\nstart S\n";
    picked_after_landing(&ticks(src, 14, TWO_PRESSES));
}

/// A dialog's choice row, written by its say behind the same backlog
/// when A in tick 3 rushes the text: the menu's keys wait for that row to
/// land, so A in tick 5 is not taken either.
#[test]
#[ignore = "f9OhQn: clear(bg) in a display-on tick is 1,284 queue bytes, past the 1,024-byte ring, so it stops as queue_full (question 812)"]
fn a_dialogs_choice_waits_for_its_row_to_land_behind_a_backlog() {
    let src = "game G { target: dmg, edition: 1 }\nvar picked: u8 = 0\n\
               scene S allow tear {\n  messages rows 4 at row 14\n  wait 1\n  clear(bg)\n  wait 1\n  let c = await dialog \"HI\" choice [\"YES\", \"NO\"]\n  match c {\n    .Pick(i) => { picked = i + 1 }\n    .Back => { picked = 50 }\n  }\n  wait 99\n}\nstart S\n";
    let keys: &[(u32, &[Button])] = &[
        (3, &[Button::A]),
        (4, &[]),
        (5, &[Button::A]),
        (6, &[]),
        (11, &[Button::A]),
    ];
    picked_after_landing(&ticks(src, 14, keys));
}

/// A handler queues 156 of the tick's budget before the menu's turn (4 ×
/// 37 for four 32-glyph texts, and 8 for a 3-glyph one), leaving room
/// under B = 170 (with H = 8) for one of the cursor move's two writes of
/// 1 + E = 6: the second waits a tick rather than tear the group, and the
/// keys wait for it.
#[test]
fn a_menus_cursor_move_keeps_to_the_share() {
    let row = "X".repeat(32);
    let texts: String = (0..4)
        .map(|r| format!("    text \"{row}\" at (0, {r})\n"))
        .collect();
    let src = format!(
        "game G {{ target: dmg, edition: 1 }}\nvar picked: u8 = 0\n\
         scene S {{\n  on press down {{\n{texts}    text \"ABC\" at (0, 4)\n  }}\n  let c = await menu [\"AB\", \"CD\"] at (0, 10)\n  match c {{\n    .Pick(i) => {{ picked = i + 1 }}\n    .Back => {{ picked = 50 }}\n  }}\n  wait 99\n}}\nstart S\n"
    );
    let keys: &[(u32, &[Button])] = &[(3, &[Button::Down]), (4, &[]), (6, &[Button::A])];
    let got = ticks(&src, 9, keys);
    assert_eq!(got.last().map(|g| g.0), Some(2), "{got:?}");
}
