//! Review rv118's findings, fixed: `any` and `all` skip a member killed
//! this tick only in a pool or a protocol, as `for` does (F1); a text
//! stops rendering once it passes the cells of the hardware's tile map,
//! the debug check `text_outside_map` (question 465) raised as it renders
//! rather than on its finished glyphs (F2).

use ldh_interp::{DebugCheck, RunError, TestOutcome};

use crate::support::{input, parse_clean, run};
use crate::waits::outcomes;

fn one(src: &str) -> TestOutcome {
    let mut o = outcomes(src);
    assert_eq!(o.len(), 1, "{o:?}");
    o.pop().unwrap().1
}

/// `any` and `all` over an array of a protocol's references visit a
/// reference killed this tick, as `for` over it does: only a pool or a
/// protocol named as the set skips it (04 §3 ▸ Kill during iteration).
#[test]
fn any_over_an_array_of_protocol_references_visits_a_killed_one() {
    let o = one("protocol Hurt {
  hp: u8
}
actor B: Hurt 8x8 {
  hp: u8 = 1
  loop { yield }
}
pool bs: B[2]
var n: u8 = 0
var some: bool = false
var each: bool = true
scene S {
  if let x = spawn B(hp: 5) in bs {
    let a: Hurt[1] = [x]
    kill x
    for y in a {
      n = n + 1
    }
    some = any(a, n == 1)
    each = all(a, n == 0)
  }
  wait 100
}
start S
test T \"array\" in S {
  tick 4
  expect n == 1
  expect some == true
  expect each == false
}
");
    assert_eq!(o, TestOutcome::Passed);
}

/// A pool still skips its member killed this tick, under `any`, `all`
/// and `for` alike.
#[test]
fn any_over_a_pool_still_skips_a_member_killed_this_tick() {
    let o = one("actor B 8x8 {
  loop { yield }
}
pool bs: B[2]
var n: u8 = 0
var some: bool = true
var each: bool = false
scene S {
  if let x = spawn B() in bs {
    kill x
    for y in bs {
      n = n + 1
    }
    some = any(bs, true)
    each = all(bs, false)
  }
  wait 100
}
start S
test T \"pool\" in S {
  tick 4
  expect n == 0
  expect some == false
  expect each == true
}
");
    assert_eq!(o, TestOutcome::Passed);
}

const GAME: &str = "game G { target: dmg, edition: 1 }\n";

/// The background map's cells on `dmg`: 32 × 32.
const CELLS: u32 = 1024;

/// A chain of `n` stored texts in a top-level array, each naming the one
/// before twice, so `a[n - 1]` shows 2^(n − 1) glyphs; `top` shows
/// `a[n - 1]` and then `a[k]`, an index past the array that stops the run
/// (`bounds`) if the render ever reaches it.
fn chain(n: usize) -> String {
    let mut body = String::from("  a[0] = \"x\"\n");
    for i in 1..n {
        body.push_str(&format!("  a[{i}] = \"{{a[{0}]}}{{a[{0}]}}\"\n", i - 1));
    }
    body.push_str(&format!("  top = \"{{a[{}]}}{{a[k]}}\"\n", n - 1));
    body
}

fn source(globals: &str, settings: &str, body: &str, tail: &str) -> String {
    format!(
        "{GAME}var a: text[12]\nvar top: text\nvar k: u8 = 99\n{globals}scene S {{\n{settings}{}{body}  wait 9\n}}\nstart S\n{tail}",
        chain(12)
    )
}

fn stop(src: &str) -> Result<(), RunError> {
    let files = parse_clean("t.ldh", src);
    run(&files, &input(30, &[])).map(|_| ())
}

fn past_map(r: Result<(), RunError>, col: i64, row: i64) {
    match r {
        Err(RunError::Debug {
            check:
                DebugCheck::TextPastMap {
                    col: c,
                    row: w,
                    cells,
                },
            ..
        }) => assert_eq!((c, w, cells), (col, row, CELLS)),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_stored_text_past_the_maps_cells_stops_before_rendering_the_rest() {
    past_map(stop(&source("", "", "  text top at (0, 0)\n", "")), 0, 0);
}

#[test]
fn a_template_shown_at_once_stops_past_the_maps_cells() {
    past_map(
        stop(&source("", "", "  text \"{a[11]}{a[k]}\" at (0, 0)\n", "")),
        0,
        0,
    );
}

#[test]
fn a_centered_text_past_the_maps_cells_stops() {
    past_map(stop(&source("", "", "  center(top, 0)\n", "")), 0, 0);
}

/// A text of 1,025 glyphs, every one rendered, is past the map from any
/// cell too, and stops as the same check.
#[test]
fn a_text_of_one_more_glyph_than_the_map_has_cells_stops() {
    past_map(
        stop(&source("", "", "  text \"{a[10]}!\" at (0, 0)\n", "")),
        0,
        0,
    );
}

/// A text of exactly the map's cells, from its first, is rendered whole
/// (the stop does not fire a glyph early) and stops with `text_too_long`,
/// past 128 glyphs (leaf xYDHN2, question 862 (b); this asserted that it
/// ran, before the ruling).
#[test]
fn a_text_of_exactly_the_maps_cells_runs() {
    assert_eq!(
        stop(&source("", "", "  text a[10] at (0, 0)\n", "")),
        Err(RunError::Debug {
            tick: 0,
            check: DebugCheck::DrawnTooLong {
                glyphs: 1024,
                limit: 128
            }
        })
    );
}

#[test]
fn a_menu_item_past_the_maps_cells_stops() {
    let r = stop(&source("", "", "  let c = await menu [top, \"B\"]\n", ""));
    assert!(
        matches!(
            r,
            Err(RunError::Debug {
                check: DebugCheck::TextPastMap { cells: CELLS, .. },
                ..
            })
        ),
        "{r:?}"
    );
}

#[test]
fn a_targets_menus_name_past_the_maps_cells_stops() {
    let r = stop(&source(
        "record Foe { name: text, hp: u8 }\nvar foes: Foe[1]\n",
        "",
        "  foes[0] = Foe(name: top, hp: 1)\n  let t = await menu targets foes\n",
        "",
    ));
    assert!(
        matches!(
            r,
            Err(RunError::Debug {
                check: DebugCheck::TextPastMap { cells: CELLS, .. },
                ..
            })
        ),
        "{r:?}"
    );
}

/// A dialog's choice renders as far as one past the map's cells and no
/// further, so its `a[k]` is never read. Its row then waits for a tick's
/// share that could hold it, which none can (say.rs ▸ the choice row has
/// no `whole` escape, as a menu's draw has), so the run goes on rather
/// than stopping: a separate defect, recorded on leaf BOWt9e.
#[test]
fn a_dialogs_choice_stops_rendering_past_the_maps_cells() {
    let r = stop(&source(
        "",
        "  messages rows 4 at row 14\n",
        "  let c = await dialog \"HI\" choice [top, \"NO\"]\n",
        "",
    ));
    assert!(
        !matches!(
            r,
            Err(RunError::Debug {
                check: DebugCheck::Bounds { .. },
                ..
            })
        ),
        "{r:?}"
    );
}

/// A say pages a text longer than its box (04 §7 ▸ Wrapping), but since
/// rulings ▸ Ninety-fourth round 1 (question 604 (a)) no text shows more
/// than a text place holds, the map's cells: 2,048 glyphs stop as
/// `text_too_long` (this test said they paged on, before the ruling; the
/// limit's own tests are say_length.rs). Since question 920 (a) the limit
/// is 128 glyphs, which the check names.
#[test]
fn a_say_longer_than_the_maps_cells_stops() {
    let r = stop(&source(
        "",
        "  messages rows 4 at row 14\n",
        "  await say a[11] speed max\n",
        "",
    ));
    assert!(
        matches!(
            r,
            Err(RunError::Debug {
                check: DebugCheck::SayTooLong { limit: 128 },
                ..
            })
        ),
        "{r:?}"
    );
}

/// `shown` of a text past the map's cells is false: no screen row holds
/// it, and its render stops there rather than reading on.
#[test]
fn shown_of_a_text_past_the_maps_cells_is_false() {
    let src = source(
        "",
        "",
        "",
        "test T \"shown\" in S {\n  tick 1\n  expect !shown(top)\n}\n",
    );
    let src = src.strip_prefix(GAME).unwrap();
    assert_eq!(one(src), TestOutcome::Passed);
}
