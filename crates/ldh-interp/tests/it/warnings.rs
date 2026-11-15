//! The run's warning list (rulings ▸ Eighty-eighth round 7 (e), question
//! 520 (e)): a warning lets the run go on, and each site warns once. The
//! camera clamp is its first, W-CAMERA-CLAMPED (04 §7 ▸ Camera: "writes
//! beyond the map's size warn in the interpreter").

use ldh_diag::{Code, Diagnostic, Severity};
use ldh_interp::{Control, RunEnd, RunOptions};

use crate::support::{check, input, parse_clean};

const GAME: &str = "game G { target: dmg, edition: 1 }\ntiles ts (empty, wall)\n";

/// The warnings a run of `ticks` ticks of `src` gives, and its last
/// record's camera.
fn warnings(src: &str, ticks: u32) -> (Vec<Diagnostic>, (i64, i64)) {
    let files = parse_clean("t.ldh", src);
    let checked = check(&files);
    let s = ldh_interp::play(
        &checked,
        &RunOptions::default(),
        &input(ticks, &[]),
        &mut |_| Control::Go,
    )
    .unwrap();
    assert_eq!(s.end.as_ref().ok(), Some(&RunEnd::Finished), "{:?}", s.end);
    let c = &s.record().unwrap().camera;
    (s.warnings().to_vec(), (c.x, c.y))
}

/// A write past the hardware map (a scene with no map: 0 to 96 across)
/// is held and warns; the same statement run again in later ticks warns
/// no more.
#[test]
fn a_clamped_camera_write_warns_once_per_site() {
    let src =
        format!("{GAME}scene S {{\n  loop {{\n    camera.x = 300\n    yield\n  }}\n}}\nstart S\n");
    let (w, camera) = warnings(&src, 5);
    assert_eq!(camera, (96 << 8, 0));
    assert_eq!(w.len(), 1, "{w:?}");
    let d = &w[0];
    assert_eq!(d.code, Code::CameraClamped);
    assert_eq!(d.severity, Severity::Warning);
    assert_eq!(
        d.message,
        "camera.x = 300 is outside 0 to 96 in scene S, so the camera holds at 96"
    );
    assert_eq!(
        d.remedy.as_deref(),
        Some("keep camera.x within 0 to 96, or ignore this where the hold is meant")
    );
    assert_eq!(
        (d.primary.file.as_str(), d.primary.line, d.primary.col),
        ("t.ldh", 5, 5)
    );
}

/// Two sites warn once each, in the order they first clamp; a write
/// that both axes overrun names the first.
#[test]
fn each_site_warns_in_turn() {
    let src = format!(
        "{GAME}scene S {{\n  loop {{\n    camera = (5, 200)\n    yield\n    camera = (-8, -9)\n    yield\n  }}\n}}\nstart S\n"
    );
    let (w, _) = warnings(&src, 6);
    let got: Vec<(u32, &str)> = w
        .iter()
        .map(|d| (d.primary.line, d.message.as_str()))
        .collect();
    assert_eq!(
        got,
        [
            (
                5,
                "camera.y = 200 is outside 0 to 112 in scene S, so the camera holds at 112"
            ),
            (
                7,
                "camera.x = -8 is outside 0 to 96 in scene S, so the camera holds at 0"
            ),
        ]
    );
}

/// A write within the map warns nothing.
#[test]
fn a_write_within_the_map_warns_nothing() {
    let src = format!(
        "{GAME}scene S {{\n  camera = (96, 112)\n  wait 1\n  camera.x -= 0.5\n  wait 9\n}}\nstart S\n"
    );
    let (w, camera) = warnings(&src, 3);
    assert_eq!(camera, ((96 << 8) - 128, 112 << 8));
    assert!(w.is_empty(), "{w:?}");
}
