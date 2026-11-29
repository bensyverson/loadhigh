//! Review rv109's probes of 1fa12535 (recycling, `when` edges, writes
//! landing before keys, nesting), 149f25e6 (overlay rows) and 52ab975e
//! (blit's debug check).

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
/// Accepted, so the interpreter's run-on and share guards stay tested
/// (project/gotchas.md ▸ an executor guard the checker pre-empts).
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

/// A press of A in each of ticks 10, 20, 30 and 40.
const PRESSES: &[(u32, &[Button])] = &[
    (10, &[Button::A]),
    (11, &[]),
    (20, &[Button::A]),
    (21, &[]),
    (30, &[Button::A]),
    (31, &[]),
    (40, &[Button::A]),
    (41, &[]),
];

/// A `dialog` whose choice row is longer than a tick's share can hold
/// (B − H − E = 157 glyphs on dmg; here 1 + 80 + 1 + 1 + 80 = 163). The
/// say wrote the row only when the share held it whole (say.rs ▸ step), so
/// it waited forever, every A press answering nothing (rv109 F1). It now
/// goes in alone in a tick with nothing else queued, as a menu's write
/// does (menu.rs ▸ draw, `share.whole()`), for the queue to judge. Here
/// that is the run-on rule (leaf o3jjsG): the row runs on past the box's
/// last row, 17, into row 18, which no scene declares, so the run stops
/// there rather than wait.
#[test]
fn rv109_a_dialog_whose_choice_row_outgrows_the_share_ends() {
    let a = "A".repeat(80);
    let b = "B".repeat(80);
    let src = format!(
        "var picked: u8 = 0\nscene S {{\n  messages rows 4 at row 14\n  let c = await dialog \"HI\" choice [\"{a}\", \"{b}\"]\n  match c {{\n    .Pick(i) => {{ picked = i + 1 }}\n    .Back => {{ picked = 50 }}\n  }}\n  loop {{ yield }}\n}}\nstart S\n"
    );
    match forced(&src, 45, PRESSES) {
        Err(RunError::Debug {
            check: DebugCheck::FixedRowUndeclared { row: 18 },
            ..
        }) => {}
        other => panic!("expected fixed_row_undeclared at row 18, got {other:?}"),
    }
}

/// The overlong row of F1 where every row it runs on through is declared
/// (from (1, 11) through row 16, crossing a page at $9E00): written alone,
/// its group is over B, so it tears, which outside `allow tear` is the
/// debug error `tear_unallowed` (04 §7: a group over B is an error by
/// default), not a wait.
#[test]
fn rv109_a_dialog_whose_declared_choice_row_outgrows_the_share_tears() {
    let a = "A".repeat(80);
    let src = format!(
        "var picked: u8 = 0\nscene S {{\n  hud top 1 overlay 12..17\n  messages rows 4 at row 8\n  let c = await dialog \"HI\" choice [\"{a}\", \"{a}\"]\n  match c {{\n    .Pick(i) => {{ picked = i + 1 }}\n    .Back => {{ picked = 50 }}\n  }}\n  loop {{ yield }}\n}}\nstart S\n"
    );
    match forced(&src, 45, PRESSES) {
        Err(RunError::Debug {
            check: DebugCheck::UnallowedTear,
            ..
        }) => {}
        other => panic!("expected tear_unallowed, got {other:?}"),
    }
}

/// The same inside `allow tear { }`: the row's group may tear, so it
/// drains over the ticks it takes and A picks.
#[test]
fn rv109_a_dialog_whose_choice_row_outgrows_the_share_tears_when_allowed() {
    let a = "A".repeat(80);
    let src = format!(
        "var picked: u8 = 0\nscene S {{\n  hud top 1 overlay 12..17\n  messages rows 4 at row 8\n  allow tear {{\n    let c = await dialog \"HI\" choice [\"{a}\", \"{a}\"]\n    match c {{\n      .Pick(i) => {{ picked = i + 1 }}\n      .Back => {{ picked = 50 }}\n    }}\n  }}\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let r = forced(&src, 45, PRESSES).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(var(&r, "picked"), 1);
}

/// The boundary: a row of exactly 157 glyphs (1 + 77 + 1 + 1 + 77) fits
/// the share and A picks. The row runs on from the box's last row, 11,
/// through row 15 (question 451 (c)), so a bottom HUD declares the rows
/// below the box: the fixed layer shows only its declared rows, and a
/// draw on any other stops (leaf o3jjsG; the box was rows 14 to 17, and the
/// row ran on into row 18). The fixed layer's rows are the window map's
/// rows in order (question 917 (a)), the box's 0 to 3 and the HUD's 4 to
/// 9, so the run is window rows 3 to 7, one 256-byte page of the map; one
/// crossing a page is shaped into two entries, an E more than the say's
/// share counts, and tears. (With a top HUD row and an overlay of 12 to
/// 16, as this was written, the run is window rows 4 to 8, across a page,
/// since the window map's rows no longer follow the screen's.)
#[test]
fn rv109_a_dialog_whose_choice_row_just_fits_the_share_ends() {
    let a = "A".repeat(77);
    let src = format!(
        "var picked: u8 = 0\nscene S {{\n  hud bottom 6\n  messages rows 4 at row 8\n  let c = await dialog \"HI\" choice [\"{a}\", \"{a}\"]\n  match c {{\n    .Pick(i) => {{ picked = i + 1 }}\n    .Back => {{ picked = 50 }}\n  }}\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let r = forced(&src, 45, PRESSES).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(var(&r, "picked"), 1);
}

/// The control: a 20-glyph row is written and A picks.
#[test]
fn rv109_a_dialog_with_a_short_choice_row_ends() {
    let src = "var picked: u8 = 0\nscene S {\n  messages rows 4 at row 14\n  let c = await dialog \"HI\" choice [\"YES\", \"NO\"]\n  match c {\n    .Pick(i) => { picked = i + 1 }\n    .Back => { picked = 50 }\n  }\n  loop { yield }\n}\nstart S\n";
    let r = outcome(src, 45, PRESSES).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(var(&r, "picked"), 1);
}

/// A recycling spawn from inside a new member's default, into the same
/// full one-slot pool, whose only slot holds the half-made member
/// (reserved, not yet in the spawn order): replaced.rs ▸ recycle found no
/// oldest and gave None, though 04 ▸ 3 says a recycling pool's spawn
/// cannot fail, and reading `b.hp` stopped the run with `dead_actor` (rv109
/// F3). Refused since rulings ▸ Hundred-seventh round 4 (leaf `PWjDxd`): a
/// kind's field default may not spawn its own kind, so the interpreter
/// does not run it.
#[test]
fn rv109_a_recycling_spawn_from_a_half_made_members_default() {
    let src = "var go: u8 = 0\nvar got: u8 = 0\n\
               proc more() -> u8 {\n  if go == 1 {\n    go = 0\n    let b = spawn Shot(hp: 5) in shots\n    got = b.hp + 1\n  }\n  return 3\n}\n\
               actor Shot 8x8 {\n  hp: u8 = 0\n  k: u8 = more()\n  loop { yield }\n}\n\
               pool shots: Shot[1] recycle\n\
               scene S {\n  go = 1\n  spawn Shot(hp: 1) in shots\n  loop { yield }\n}\nstart S\n";
    crate::support::not_run(
        &parse_clean("t.ldh", &format!("{HEAD}{src}")),
        "D-DEFAULT-SPAWNS-OWN-KIND",
    );
}

/// Sound: a text at a run-time row inside the message box, or a bottom
/// HUD, below a top HUD is a declared row, so draw.rs ▸ fixed_row_shown
/// lets it run.
#[test]
fn rv109_a_text_in_the_box_or_a_bottom_hud_below_a_top_hud_runs() {
    for (settings, row) in [
        ("  hud top 1\n  messages rows 4 at row 14\n", 15),
        ("  hud top 1\n  hud bottom 2\n", 17),
        ("  hud top 2 overlay 5\n  messages rows 4 at row 14\n", 5),
    ] {
        let src = format!(
            "var r: u8 = {row}\nproc banner(row: u8) {{ text \"P\" at (0, row) on fixed }}\nscene S {{\n{settings}  banner(r)\n  text \"Q\" at (2, r)\n  wait 3\n}}\nstart S\n"
        );
        let got = outcome(&src, 3, &[]).map(|_| ());
        assert_eq!(got, Ok(()), "{settings}");
    }
}
