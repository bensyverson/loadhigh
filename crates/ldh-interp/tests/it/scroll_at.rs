//! Leaf rqenYl: `scroll_x_at(line)` and `scroll_y_at(line)` in a test (07 ▸
//! Test statements ▸ A line's scroll; rulings ▸ Twenty-sixth round 2): the
//! horizontal or vertical scroll a screen line is drawn with, a shown
//! band's value on it, else the scene's own scroll, the camera's. The
//! interpreter reads it from the bands phase 6 filled (raster.rs ▸ Bands),
//! which the trace and the framebuffer read too.

use ldh_interp::{DebugCheck, RunError, TestOutcome};

use crate::waits::outcomes;

const HEAD: &str = "let ROAD: u8[4] = [1, 2, 3, 4]\n\
var t: u8 = 0\n\
raster road scroll.x {\n  lines 0..16: ROAD[line & 3] +% t\n  lines 100..104: 7\n}\n\
raster lift scroll.y {\n  lines 20..22: t\n}\n\
scene S {\n  raster road\n  raster lift\n  loop {\n    t = t + 1\n    yield\n  }\n}\n\
scene Bare {\n  loop { yield }\n}\n\
start S\n";

fn one(tests: &str) -> TestOutcome {
    let mut o = outcomes(&format!("{HEAD}{tests}"));
    assert_eq!(o.len(), 1, "{o:?}");
    o.remove(0).1
}

/// A band's value on its lines, read after the tick that filled it, and
/// the value follows the state tick by tick.
#[test]
fn a_bands_line_reads_its_value() {
    let o = one(
        "test T \"band\" in S {\n  tick 1\n  expect scroll_x_at(0) == 2\n  \
expect scroll_x_at(3) == 5\n  expect scroll_x_at(101) == 7\n  expect scroll_y_at(20) == 1\n  \
tick 1\n  expect scroll_x_at(0) == 3\n  expect scroll_y_at(21) == 2\n}\n",
    );
    assert_eq!(o, TestOutcome::Passed);
}

/// A line no band names, and the scroll the other axis' band does not
/// move, is the scene's own scroll, the camera's.
#[test]
fn a_line_no_band_names_is_the_scenes_own_scroll() {
    let o = one(
        "test T \"own\" in S {\n  tick 1\n  expect scroll_x_at(50) == 0\n  \
expect scroll_y_at(50) == 0\n  expect scroll_y_at(0) == 0\n  expect scroll_x_at(20) == 0\n}\n",
    );
    assert_eq!(o, TestOutcome::Passed);
}

/// The camera's scroll is the scene's own, as the picture draws it.
#[test]
fn the_cameras_scroll_shows_on_a_line_no_band_names() {
    let o = outcomes(
        "raster r scroll.x {\n  lines 0..8: 9\n}\n\
scene S {\n  raster r\n  camera = (24, 40)\n  loop { yield }\n}\n\
start S\n\
test T \"cam\" in S {\n  tick 1\n  expect scroll_x_at(2) == 9\n  expect scroll_x_at(60) == 24\n  \
expect scroll_y_at(60) == 40\n  expect scroll_y_at(2) == 40\n}\n",
    );
    assert_eq!(o.len(), 1, "{o:?}");
    assert_eq!(o[0].1, TestOutcome::Passed, "{o:?}");
}

/// A scene with no band reads the camera on every line, and a `goto` out
/// of a scene with bands drops them.
#[test]
fn a_scene_with_no_band_has_only_its_own_scroll() {
    let o = outcomes(
        "raster r scroll.x {\n  lines 0..8: 9\n}\n\
scene A {\n  raster r\n  yield\n  goto B\n}\n\
scene B {\n  loop { yield }\n}\n\
start A\n\
test T \"gone\" in A {\n  tick 1\n  expect scroll_x_at(2) == 9\n  tick 2\n  \
expect scroll_x_at(2) == 0\n}\n",
    );
    assert_eq!(o.len(), 1, "{o:?}");
    assert_eq!(o[0].1, TestOutcome::Passed, "{o:?}");
}

/// A comparison that is false fails the test with both sides' values.
#[test]
fn a_wrong_scroll_fails_the_expect() {
    let o = one("test T \"bad\" in S {\n  tick 1\n  expect scroll_x_at(0) == 99\n}\n");
    assert!(matches!(o, TestOutcome::Failed { .. }), "{o:?}");
}

/// A line past the screen's last is a debug check, a bounds fault at the
/// line, since no line there is drawn.
#[test]
fn a_line_past_the_screen_is_a_bounds_check() {
    let o = one("test T \"past\" in S {\n  tick 1\n  expect scroll_x_at(200) == 0\n}\n");
    match o {
        TestOutcome::Stopped {
            error:
                RunError::TestDebug {
                    check:
                        DebugCheck::Bounds {
                            index: 200,
                            len: 144,
                        },
                    ..
                },
            ..
        } => {}
        other => panic!("expected a bounds check, got {other:?}"),
    }
}
