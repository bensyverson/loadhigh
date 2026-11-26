//! Review rv256's probes of 63ea6a58 (streamer.rs ▸ hardware_maps: the
//! hardware tile map read past the stop after tick k - 1, at
//! `MainLoop.begin` or `CutBetween.body`). Each shape is compared with the
//! interpreter by trace and by the hardware tile map at every tick; each
//! needs gbcli and fails without it.

use crate::support::gbcli;

fn need_gbcli() {
    assert!(gbcli().is_some(), "rv256 probes need gbcli (set LDH_GBCLI)");
}

/// A cut body that moves the camera one column, few enough lines that a
/// following tick's budgeted queue holds them all: a ROM that left the
/// body's lines to the next tick would show them landed at every tick the
/// reader reads.
const CUT_ONE_COLUMN: &str = r#"var n: u8 = 0
actor Hero 8x8 {
  wait 3
  camera.x = 40
  cut {
    camera = (48, 0)
  }
  n = 1
  wait 9999
}
scene Level {
  map big
  spawn Hero()
  wait 9999
}
start Level
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv256_a_cut_body_that_moves_one_column_agrees_at_every_tick() {
    need_gbcli();
    let src = crate::streamer::program(64, 64, "", CUT_ONE_COLUMN);
    let at: Vec<u32> = (1..16).collect();
    crate::streamer::streams_as_the_interpreter("rv256-cut1", &src, 16, &at);
}

/// CUT_ONE_COLUMN on a map 18 rows tall: the column's 18 cells.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv256_a_short_cut_body_column_agrees_at_every_tick() {
    need_gbcli();
    let src = crate::streamer::program(64, 18, "", CUT_ONE_COLUMN);
    let at: Vec<u32> = (1..16).collect();
    crate::streamer::streams_as_the_interpreter("rv256-cut1short", &src, 16, &at);
}

/// A scene's first tick, run with the display off, that moves the camera
/// (its lines written straight to the map) and then arms a cut whose body
/// moves it again: both kinds of direct write in one tick's gap.
const FIRST_TICK_MOVE_THEN_CUT: &str = r#"var t: u16 = 0
scene Level {
  map big
  camera = (40, 16)
  cut { camera = (96, 24) }
  every frame {
    t += 1
    if t <= 10 { camera.x += 3 }
  }
  wait 9999
}
start Level
"#;

#[test]
fn rv256_a_first_tick_move_then_cut_agrees_at_every_tick() {
    need_gbcli();
    let src = crate::streamer::program(64, 64, "", FIRST_TICK_MOVE_THEN_CUT);
    let at: Vec<u32> = (1..14).collect();
    crate::streamer::streams_as_the_interpreter("rv256-firstcut", &src, 14, &at);
}

/// A cut whose body goes to another scene with a scrolled map: the read
/// for the tick after the arming stops at `CutBetween.body`, and the next
/// one past the new scene's display-off first tick.
const CUT_GOTO: &str = r#"var n: u8 = 0
actor Hero 8x8 {
  wait 3
  camera.x = 24
  cut { goto Other }
  wait 9999
}
scene Level {
  map big
  spawn Hero()
  wait 9999
}
scene Other {
  map big
  camera = (120, 40)
  every frame { camera.x += 2 }
  wait 9999
}
start Level
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv256_a_cut_body_goto_agrees_at_every_tick() {
    need_gbcli();
    let src = crate::streamer::program(64, 64, "", CUT_GOTO);
    let at: Vec<u32> = (1..14).collect();
    crate::streamer::streams_as_the_interpreter("rv256-cutgoto", &src, 14, &at);
}
