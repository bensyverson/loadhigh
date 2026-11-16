//! The camera streamer catches up within B (question 729 (b), rulings ▸
//! Ninety-ninth round 2): last in phase 6, before tile streaming, it
//! queues as many of the lines still due as the tick's other writes leave
//! room for, splitting a line where the room ends; the ring's lead (five
//! behind, six ahead on `dmg`) absorbs the lag, and a line the screen
//! shows before it has landed is the camera-speed debug check.

use ldh_interp::{DebugCheck, RunError};
use ldh_target::stream::Axis;

use crate::stream_view::{HEAD, error_of, frames_match, map_decl, pattern};

/// A 64 × 17 map of the pattern, `storage` as given, then `rest`.
fn wide(storage: &str, rest: &str) -> String {
    format!(
        "{HEAD}{}{rest}",
        map_decl("wide", storage, &pattern(64, 17))
    )
}

fn camera_too_fast(e: Option<RunError>) -> (u32, Axis, u16) {
    match e {
        Some(RunError::Debug {
            check: DebugCheck::CameraTooFast { axis, line },
            tick,
        }) => (tick, axis, line),
        e => panic!("expected the camera-speed check, got {e:?}"),
    }
}

/// Right at `speed` px a tick for `half` ticks, then back.
fn scroll(speed: u8, half: u32) -> String {
    wide(
        "",
        &format!(
            "var t: u16 = 0
scene Level {{
  map wide
  every frame {{
    t += 1
    if t <= {half} {{ camera.x += {speed} }} else {{ camera.x -= {speed} }}
  }}
  wait 9999
}}
start Level
"
        ),
    )
}

#[test]
fn a_column_and_a_half_a_tick_is_split_over_ticks_and_never_shows_late() {
    // 12 px a tick gains 1.5 columns, 25.5 rows; a tick's room, 170 − 8,
    // holds 27 one-byte entries, so columns are split and the lag stays
    // inside the lead.
    let g = pattern(64, 17);
    let cams = frames_match(&scroll(12, 30), 60, 17, &|_| Some(g.clone()));
    assert!(cams.contains(&(352, 0)), "{cams:?}");
    assert_eq!(cams.last(), Some(&(0, 0)));
}

#[test]
fn three_columns_a_tick_outruns_the_lead() {
    // Two columns a tick tore until question 729 (b) (streamer.rs's
    // two_columns_in_one_tick_tear); now they lag, and at 16 px the lag
    // reaches the screen only near the map's end (tick 20, column 61, by
    // `ldh trace`), so three a tick pins the check.
    let (tick, axis, _) = camera_too_fast(error_of(&scroll(24, 30), 30));
    assert_eq!(axis, Axis::X);
    assert!(tick > 2, "the lead absorbs the first ticks: {tick}");
}

#[test]
fn a_jump_within_the_lead_lags_without_showing_an_undrawn_column() {
    // From 200 (ring 20..51) right 40 px, five columns: it gains 52 to 56,
    // past the screen's last column, 49; then left 40 px, gaining 24 to 20.
    let src = wide(
        "",
        "scene Level {\n  map wide\n  cut { camera.x = 200 }\n  wait 2\n  camera.x = 240\n  wait 2\n  camera.x = 200\n  wait 99\n}\nstart Level\n",
    );
    let g = pattern(64, 17);
    frames_match(&src, 12, 17, &|_| Some(g.clone()));
}

#[test]
fn a_column_beside_eleven_settiles_lands_over_two_ticks_and_never_tears() {
    // This tore until question 729 (b) (streamer.rs's
    // a_column_with_eleven_settiles_tears): the settiles take 11 × 6 of the
    // tick's room, which leaves 16 of the gained column 32's rows; its 17th
    // lands the next tick. Column 32 is off the screen (6 to 25), so
    // nothing shows late.
    let sets: String = (0..11)
        .map(|i| format!("  settile(wide, {i}, 16, ts.wall)\n"))
        .collect();
    let src = wide(
        "edits 16",
        &format!(
            "scene Level {{\n  map wide\n  wait 2\n  camera.x = 48\n{sets}  wait 99\n}}\nstart Level\n"
        ),
    );
    let mut g = pattern(64, 17);
    g[16][..11].fill(true);
    frames_match(&src, 6, 17, &|t| (t >= 2).then(|| g.clone()));
}

#[test]
fn a_jump_in_the_scenes_first_tick_is_drawn_whole_with_the_display_off() {
    let src = wide(
        "",
        "scene Level {\n  map wide\n  camera.x = 300\n  wait 99\n}\nstart Level\n",
    );
    let g = pattern(64, 17);
    let cams = frames_match(&src, 4, 17, &|_| Some(g.clone()));
    assert_eq!(cams[0], (300, 0));
}
