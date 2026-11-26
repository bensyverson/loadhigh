//! Leaf qMT4Z1: `show_at(line)` in a test (07 ▸ Test statements, Revision
//! 1557): the value of the `show` band naming the line, true on a line none
//! names, read from the bands the last tick's phase 6 filled (the frame
//! that tick publishes, as `scroll_x_at` is). A line past the screen's last
//! is the debug check `bounds`, as `scroll_x_at`'s.

use ldh_interp::{DebugCheck, RunError, TestOutcome};

use crate::waits::outcomes;

const HEAD: &str = "var t: u8 = 0\n\
raster veil show {\n  lines 8..16: false\n  lines 20..24: t >= 2\n}\n\
scene S {\n  raster veil\n  loop {\n    t = t + 1\n    yield\n  }\n}\n\
scene Bare {\n  loop { yield }\n}\n\
start S\n";

fn one(tests: &str) -> TestOutcome {
    let mut o = outcomes(&format!("{HEAD}{tests}"));
    assert_eq!(o.len(), 1, "{o:?}");
    o.remove(0).1
}

#[test]
fn a_band_value_reads_per_line_and_follows_the_state_tick_by_tick() {
    let o = one(
        "test T \"band\" in S {\n  tick 1\n  expect !show_at(8)\n  expect !show_at(15)\n  \
expect show_at(16)\n  expect show_at(7)\n  expect !show_at(20)\n  \
tick 1\n  expect show_at(20)\n  expect show_at(23)\n  expect show_at(24)\n}\n",
    );
    assert_eq!(o, TestOutcome::Passed);
}

#[test]
fn the_first_and_last_lines_of_the_screen_are_readable() {
    let o =
        one("test T \"edges\" in S {\n  tick 1\n  expect show_at(0)\n  expect show_at(143)\n}\n");
    assert_eq!(o, TestOutcome::Passed);
}

#[test]
fn a_scene_with_no_band_shows_every_line() {
    let o = outcomes(&format!(
        "{HEAD}test T \"bare\" in Bare {{\n  tick 1\n  expect show_at(10)\n}}\n"
    ));
    assert_eq!(o[0].1, TestOutcome::Passed, "{o:?}");
}

#[test]
fn a_wrong_show_at_fails_the_expect() {
    let o = one("test T \"bad\" in S {\n  tick 1\n  expect show_at(10)\n}\n");
    assert!(matches!(o, TestOutcome::Failed { .. }), "{o:?}");
}

#[test]
fn a_line_past_the_screen_is_a_bounds_check() {
    let o = one("test T \"past\" in S {\n  tick 1\n  expect show_at(144)\n}\n");
    match o {
        TestOutcome::Stopped {
            error:
                RunError::TestDebug {
                    check:
                        DebugCheck::Bounds {
                            index: 144,
                            len: 144,
                        },
                    ..
                },
            ..
        } => {}
        other => panic!("{other:?}"),
    }
}
