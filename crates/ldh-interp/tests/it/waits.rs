//! The built-in waits `say`, `fade`, `menu` and `dialog` (04 §7 ▸ Fonts in
//! text, §9; 05 ▸ Text and font, Menus, Fades) and the test observer
//! `shown` (07 ▸ `ldh test`, question 132), each run by `ldh test` blocks;
//! `menu` and `dialog` are waits_menu.rs's.
//! The readings where the design is silent are questions 495 (the box and
//! `say`), 496 (`fade`), 497 (`menu`) and 498 (`dialog`).
//!
//! Timing: a scene's first tick is tick 0, and a test's first statement
//! runs before it; `tick n` runs n ticks; `press b` is one tick with b
//! held, so two `press a` in a row hold A across both ticks and make one
//! press: a `tick 1` between them lets go. A wait entered in a tick sees
//! only a later tick's press.

use ldh_interp::{Control, STEPS_PER_TICK, TestOptions, TestOutcome, run_tests};

use crate::support::{check, parse_clean};

// `sram:` lets a test save (D-SAVE-NEEDS-SRAM); the interpreter ignores it.
const HEAD: &str = "game Waits { target: dmg, edition: 1, sram: 8192 }\n";

/// Each test of `source` (after `HEAD`) and how it ended, by name.
pub(crate) fn outcomes(source: &str) -> Vec<(String, TestOutcome)> {
    let source = format!("{HEAD}{source}");
    let files = parse_clean("w.ldh", &source);
    let checked = check(&files);
    let errors: Vec<_> = checked
        .diagnostics
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| format!("{}: {}", d.code.name(), d.message))
        .collect();
    assert!(errors.is_empty(), "{errors:?}");
    let options = TestOptions {
        only: None,
        step_budget: STEPS_PER_TICK,
    };
    run_tests(&checked, &options, &mut || Control::Go)
        .unwrap()
        .reports
        .into_iter()
        .map(|r| (r.name, r.outcome))
        .collect()
}

/// Every test of `source` passes.
pub(crate) fn passes(source: &str) {
    for (name, outcome) in outcomes(source) {
        assert_eq!(outcome, TestOutcome::Passed, "test {name}");
    }
}

// ---- say ---------------------------------------------------------------

const SAY: &str = "\
var done: u8 = 0
scene S {
  messages rows 4 at row 14
  await say \"HI\"
  done = 1
  wait 100
}
start S
";

/// At the default speed, 2 ticks a letter (question 495, from the bake-off
/// spec's dialogue), the first letter in the say's own tick; then ▼, and
/// the say ends in the tick of a later A press.
#[test]
fn say_types_its_letters_then_waits_for_a() {
    passes(&format!(
        "{SAY}
test T \"say\" in S {{
  tick 1
  expect shown(\"H\")
  expect !shown(\"HI\")
  tick 1
  expect !shown(\"HI\")
  tick 1
  expect shown(\"HI\")
  expect shown(\"▼\")
  expect done == 0
  tick 5
  expect done == 0
  press a
  expect done == 1
}}
"
    ));
}

#[test]
fn say_speed_sets_the_ticks_a_letter_and_max_draws_the_page_at_once() {
    passes(
        "\
var done: u8 = 0
scene S {
  messages rows 4 at row 14
  await say \"ABC\" speed 1
  await say \"WXYZ\" speed max
  done = 1
  wait 100
}
start S
test T \"speed\" in S {
  tick 1
  expect shown(\"A\")
  expect !shown(\"AB\")
  tick 2
  expect shown(\"ABC\")
  press a
  expect shown(\"WXYZ\")
  expect !shown(\"ABC\")
  expect done == 0
  tick 1
  press a
  expect done == 1
}
",
    );
}

/// 04 §7: "pressing A switches it to max for the rest"; the press that
/// does so is not the one that ends the say.
#[test]
fn a_press_while_typing_draws_the_rest_and_does_not_end_the_say() {
    passes(
        "\
var done: u8 = 0
scene S {
  messages rows 4 at row 14
  await say \"ABCDEF\"
  done = 1
  wait 100
}
start S
test T \"rush\" in S {
  tick 1
  expect !shown(\"AB\")
  press a
  expect shown(\"ABCDEF\")
  expect done == 0
  tick 3
  expect done == 0
  press a
  expect done == 1
}
",
    );
}

/// A box row holds 18 glyphs (question 495), so the fifth word breaks to
/// the next line; a one-row box shows it as a second page, after A.
#[test]
fn a_say_longer_than_its_box_pages_on_a() {
    passes(
        "\
var done: u8 = 0
scene S {
  messages rows 1 at row 17
  await say \"ONE TWO THREE FOUR FIVE\" speed max
  done = 1
  wait 100
}
start S
test T \"pages\" in S {
  tick 1
  expect shown(\"ONE TWO THREE FOUR\")
  expect !shown(\"FIVE\")
  press a
  expect shown(\"FIVE\")
  expect !shown(\"ONE\")
  expect done == 0
  tick 1
  press a
  expect done == 1
}
",
    );
}

/// `speed max` draws "as fast as the write budget allows" (04 §7): the
/// box's clearing (4 × 25), a full page (4 × 19) and ▼ would be 190 with
/// the header, against B = 170, in one tick, so they spread over two and
/// the run does not tear. (Tick 0 is power-on's unbudgeted flush, so the
/// say waits a tick.)
#[test]
fn a_full_page_at_max_keeps_within_the_write_budget() {
    passes(
        "\
var done: u8 = 0
scene S {
  messages rows 4 at row 14
  wait 1
  await say \"AAAA BBBB CCCC DDDD EEEE FFFF GGGG HHHH IIII JJJJ KKKK LLLL\" speed max
  done = 1
  wait 100
}
start S
test T \"budget\" in S {
  tick 4
  expect shown(\"AAAA BBBB CCCC\")
  expect shown(\"JJJJ KKKK LLLL\")
  expect shown(\"▼\")
  press a
  expect done == 1
}
",
    );
}

/// A tick flushed with the display off is unbudgeted (04 §7 ▸ Scene
/// start: its writes "go straight to VRAM, unbudgeted"), so `speed max`
/// draws the whole page there: tick 0, and a `goto`'s new scene's first
/// tick (review rv97's suspicion).
#[test]
fn a_full_page_at_max_in_a_flushed_tick_draws_at_once() {
    passes(
        "\
scene S {
  messages rows 4 at row 14
  await say \"AAAA BBBB CCCC DDDD EEEE FFFF GGGG HHHH IIII JJJJ KKKK LLLL\" speed max
  goto R
}
scene R {
  messages rows 4 at row 14
  await say \"MMMM NNNN OOOO PPPP QQQQ RRRR SSSS TTTT UUUU VVVV WWWW XXXX\" speed max
  wait 100
}
start S
test T \"flushed\" in S {
  tick 1
  expect shown(\"JJJJ KKKK LLLL\")
  expect shown(\"▼\")
  press a
  tick 1
  expect shown(\"VVVV WWWW XXXX\")
}
",
    );
}

/// An aborted say stops typing where it stood.
#[test]
fn a_race_that_ends_a_say_stops_its_typing() {
    passes(
        "\
scene S {
  messages rows 4 at row 14
  race {
    await say \"ABCDEF\"
  } with {
    wait 3
  }
  wait 100
}
start S
test T \"abort\" in S {
  tick 10
  expect shown(\"AB\")
  expect !shown(\"ABC\")
}
",
    );
}

/// 04 §7: "a trail frozen by `suspend` mid-draw stops drawing and resumes
/// where it stopped". Unfrozen, the six letters are drawn by tick 5.
#[test]
fn a_frozen_say_stops_typing_and_resumes_where_it_stood() {
    passes(
        "\
scene S {
  messages rows 4 at row 14
  on press start { suspend others { wait 4 } }
  await say \"ABCDEF\" speed 1
  wait 100
}
start S
test T \"freeze\" in S {
  tick 1
  press start
  tick 4
  expect shown(\"AB\")
  expect !shown(\"ABCDEF\")
  tick 10
  expect shown(\"ABCDEF\")
}
",
    );
}

/// "say and dialog need a box" (`ldh help text`); the checker does not
/// refuse one without (question 495), so the run stops there.
#[test]
fn a_say_in_a_scene_with_no_box_stops_the_run() {
    let got = outcomes(
        "\
scene S {
  await say \"HI\"
}
start S
test T \"no box\" in S {
  tick 2
}
",
    );
    match &got[0].1 {
        TestOutcome::Stopped { error, .. } => {
            assert!(format!("{error:?}").contains("message box"), "{error:?}");
        }
        other => panic!("{other:?}"),
    }
}

/// A template's holes are shown as `text` shows them.
#[test]
fn a_say_shows_its_template_holes() {
    passes(
        "\
var gold: u16 = 120
scene S {
  messages rows 4 at row 14
  await say \"GOLD {gold}\" speed max
  wait 100
}
start S
test T \"hole\" in S {
  tick 1
  expect shown(\"GOLD 120\")
}
",
    );
}

// ---- fade --------------------------------------------------------------

/// `fade out 4`: after tick i of it the shift is ⌊3i ÷ 4⌋, blank at 3,
/// and the trail goes on in its fourth tick; `fade in 4` comes back
/// (question 496). Nothing is shown while the screen is blank.
#[test]
fn fade_waits_its_ticks_and_blanks_the_screen_until_it_fades_in() {
    passes(
        "\
var phase: u8 = 0
scene F {
  center(\"HELLO\", 8)
  await fade out 4
  phase = 1
  await fade in 4
  phase = 2
  wait 100
}
start F
test T \"fade\" in F {
  tick 1
  expect shown(\"HELLO\")
  tick 3
  expect phase == 0
  expect shown(\"HELLO\")
  tick 1
  expect phase == 1
  expect !shown(\"HELLO\")
  tick 3
  expect phase == 1
  tick 1
  expect phase == 2
  expect shown(\"HELLO\")
}
",
    );
}

// ---- shown -------------------------------------------------------------

/// A later write over a text's cells replaces what they show.
#[test]
fn shown_reads_what_the_cells_hold_now() {
    passes(
        "\
scene S {
  text \"AB\" at (3, 4) on bg
  wait 2
  text \"X\" at (3, 4) on bg
  wait 100
}
start S
test T \"cells\" in S {
  tick 1
  expect shown(\"AB\")
  tick 2
  expect shown(\"XB\")
  expect !shown(\"AB\")
}
",
    );
}

/// A background text the camera has scrolled off the screen is not shown.
#[test]
fn shown_is_false_for_a_text_off_the_screen() {
    passes(
        "\
scene S {
  text \"TOP\" at (0, 0) on bg
  wait 2
  camera = (0, 64)
  wait 100
}
start S
test T \"view\" in S {
  tick 1
  expect shown(\"TOP\")
  tick 2
  expect !shown(\"TOP\")
}
",
    );
}
