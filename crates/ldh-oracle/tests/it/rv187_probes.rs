//! Review rv187's probes of raster bands on the ROM (commit 2f3ec063).
//!
//! raster_rom.rs compares one frame after each of four sampled ticks. These
//! probes run the ROM from power-on with gbcli's raster timeline and hold
//! every whole frame it draws to the picture the interpreter shows after
//! some tick (drawn_frames.rs, which holds the window to it too).

use crate::drawn_frames::every_frame_with;
use crate::rv114_probes::{must_agree, ticks};

/// What is wrong with the frames the ROM draws over `frames` frames from
/// power-on; None without gbcli.
pub(crate) fn every_frame(name: &str, source: &str, frames: u32) -> Option<Vec<String>> {
    every_frame_with(name, source, frames, &[])
}

fn frames_agree(name: &str, source: &str, frames: u32) {
    must_agree(name, source, &ticks(60));
    if let Some(bad) = every_frame(name, source, frames) {
        assert!(bad.is_empty(), "{name}:\n{}", bad.join("\n"));
    }
}

const HEAD: &str = r#"game Bands { target: dmg, edition: 1 }
let WAVE: u8[32] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 7, 6, 5, 4, 3, 2, 1, 0, 255, 254, 253, 252, 251, 250, 249, 248, 249, 250, 251, 252, 253, 254, 255]
var t: u8 = 0
var sky: u8 = 0
"#;

fn one_scene(bands: &str, setting: &str) -> String {
    format!(
        "{HEAD}{bands}\nscene Main {{\n{setting}\n  text \"BANDS\" at (2, 2) on bg\n  loop {{\n    t +%= 1\n    if t & 7 == 0 {{ sky +%= 3 }}\n    yield\n  }}\n}}\nstart Main\n"
    )
}

/// The author's first case, held to every frame rather than four.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv187_every_frame_of_x_by_line_agrees() {
    let src = one_scene(
        "raster water scroll.x {\n  lines 0..16: 0\n  lines 16..48: sky\n  lines 96..144: WAVE[(line +% t) & 31]\n}",
        "  raster water",
    );
    frames_agree("rv187x", &src, 60);
}

/// One-line stretches of every kind, side by side: a band at line 0 of
/// one line, a stretch starting at line 1 (LYC 0, which LY reads during
/// line 153), two-line stretches by line, adjacent kinds on each axis,
/// and a one-line stretch at line 143.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv187_one_and_two_line_stretches_agree() {
    let src = one_scene(
        "raster a scroll.x {\n  lines 0..1: 5\n  lines 1..2: sky\n  lines 2..4: WAVE[(line +% t) & 31]\n  lines 4..5: t\n  lines 5..7: WAVE[line & 31]\n  lines 7..8: 9\n  lines 8..9: 10\n  lines 9..10: 11\n  lines 140..142: WAVE[(line +% t) & 31]\n  lines 143..144: t\n}\nraster b scroll.y {\n  lines 1..3: WAVE[(line +% t) & 31]\n  lines 3..4: sky\n  lines 4..6: WAVE[(line +% sky) & 31]\n  lines 6..9: t\n  lines 141..143: WAVE[line & 31]\n  lines 143..144: 7\n}",
        "  raster a\n  raster b",
    );
    frames_agree("rv187short", &src, 60);
}

/// A band that reads an element of a `var` array that changes: the fill's
/// snapshots must see the element change.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv187_a_band_reading_a_var_array_refills() {
    let src = r#"game Bands { target: dmg, edition: 1 }
var road: u8[4] = [0, 0, 0, 0]
var t: u8 = 0
raster a scroll.x {
  lines 8..40: road[2]
  lines 40..80: road[line & 3]
}
scene Main {
  raster a
  text "B" at (2, 2) on bg
  loop {
    t +%= 1
    road[2] = t
    road[1] = t +% 7
    yield
  }
}
start Main
"#;
    frames_agree("rv187arr", src, 40);
}

/// A band that reads a record `var`'s field and a `var` read through a
/// `fn` call.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv187_a_band_reading_a_record_field_refills() {
    let src = r#"game Bands { target: dmg, edition: 1 }
record P { a: u8, b: u8 }
var p: P = P(a: 0, b: 0)
var t: u8 = 0
fn shift(n: u8) -> u8 { return n +% t }
raster a scroll.x {
  lines 8..40: p.b
  lines 40..80: shift(3)
}
scene Main {
  raster a
  text "B" at (2, 2) on bg
  loop {
    t +%= 1
    p.b = t +% 9
    yield
  }
}
start Main
"#;
    frames_agree("rv187rec", src, 40);
}

/// A seamless goto between two scenes whose schedules differ, with a fill
/// long enough that the goto's tick overruns its frame: the lag frame must
/// show the last frame again, not the new scene's schedule over the old
/// scene's pages.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv187_a_lag_frame_after_a_seamless_goto_shows_the_last_frame() {
    let src = r#"game Bands { target: dmg, edition: 1 }
let WAVE: u8[32] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 7, 6, 5, 4, 3, 2, 1, 0, 255, 254, 253, 252, 251, 250, 249, 248, 249, 250, 251, 252, 253, 254, 255]
var t: u8 = 0
var i: u16 = 0
raster a scroll.x {
  lines 0..72: WAVE[(line +% t) & 31] +% 40
  lines 72..144: 100
}
raster b scroll.x {
  lines 0..144: WAVE[((line +% t) & 31) ^ (WAVE[(line +% 3) & 31] & 31)] +% WAVE[(line +% t +% 9) & 31]
}
scene A {
  raster a
  text "A" at (1, 1) on bg
  repeat 4 { t +%= 1; yield }
  i = 0
  while i < 700 max 2000 { i += 1 }
  goto B seamless
}
scene B {
  raster b
  text "B" at (1, 1) on bg
  repeat 4 { t +%= 1; yield }
  i = 0
  while i < 700 max 2000 { i += 1 }
  goto A seamless
}
start A
"#;
    frames_agree("rv187seam", src, 80);
}

/// raster_rom.rs's scenes case (goto with a cut between three scenes),
/// with an overrunning tick before each goto, held to every frame.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv187_every_frame_across_cut_gotos_agrees() {
    let src = r#"game Bands { target: dmg, edition: 1 }
let WAVE: u8[32] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 7, 6, 5, 4, 3, 2, 1, 0, 255, 254, 253, 252, 251, 250, 249, 248, 249, 250, 251, 252, 253, 254, 255]
var t: u8 = 0
var i: u16 = 0
raster water scroll.x {
  lines 96..144: WAVE[(line +% t) & 31]
}
raster road scroll.x {
  lines 0..16: 9
  lines 48..144: WAVE[line & 31]
}
raster hills scroll.y {
  lines 32..64: t
}
scene A {
  raster water
  text "A" at (1, 1) on bg
  repeat 6 { t +%= 1; yield }
  i = 0
  while i < 700 max 2000 { i += 1 }
  goto B
}
scene B {
  raster road
  raster hills
  text "B" at (1, 1) on bg
  repeat 6 { t +%= 1; yield }
  i = 0
  while i < 700 max 2000 { i += 1 }
  goto C
}
scene C {
  text "C" at (1, 1) on bg
  repeat 12 { t +%= 1; yield }
  goto A
}
start A
"#;
    frames_agree("rv187cuts", src, 120);
}

/// raster_rom.rs's camera case, whose ticks overrun every fourth frame,
/// held to every frame.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv187_every_frame_with_a_camera_and_lag_frames_agrees() {
    let src = r#"game Bands { target: dmg, edition: 1 }
let WAVE: u8[32] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 7, 6, 5, 4, 3, 2, 1, 0, 255, 254, 253, 252, 251, 250, 249, 248, 249, 250, 251, 252, 253, 254, 255]
var t: u8 = 0
var i: u16 = 0
raster curve scroll.x {
  lines 40..100: WAVE[(line +% t) & 31]
}
raster hills scroll.y {
  lines 0..24: 7
  lines 72..120: WAVE[line & 31] +% t
}
scene Room {
  raster curve
  raster hills
  loop {
    camera.x += 3
    camera.y += 1
    t +%= 1
    if t & 3 == 0 {
      i = 0
      while i < 900 max 1000 { i += 1 }
    }
    yield
  }
}
start Room
"#;
    frames_agree("rv187cam", src, 90);
}

/// One- and two-line stretches of both kinds side by side, under ten
/// objects on the same lines (mode 3 at its longest) and a main loop
/// that never sleeps: no entry may miss its line's HBlank.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv187_short_stretches_under_ten_objects_land_in_hblank() {
    let src = r#"game Busy { target: dmg, edition: 1 }
sprite ball 8x8 (dot)
let WAVE: u8[32] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 7, 6, 5, 4, 3, 2, 1, 0, 255, 254, 253, 252, 251, 250, 249, 248, 249, 250, 251, 252, 253, 254, 255]
var t: u8 = 0
var i: u16 = 0
raster a scroll.x {
  lines 16..17: t
  lines 17..19: WAVE[(line +% t) & 31]
  lines 19..20: 3
  lines 20..21: 4
  lines 21..23: WAVE[line & 31]
  lines 23..24: t
}
raster b scroll.y {
  lines 17..18: 2
  lines 18..20: WAVE[(line +% t) & 31]
  lines 20..21: t
  lines 22..24: WAVE[line & 31]
}
actor Ball 8x8 sprite ball {}
pool balls: Ball[10]
scene Main {
  raster a
  raster b
  for k in 0..10 { spawn Ball(pos: ((k as px) * 12 + 8, 16)) in balls }
  loop {
    t +%= 1
    i = 0
    while i < 3000 max 4000 { i += 1 }
    yield
  }
}
start Main
"#;
    let art = vec![ldh_ir::lir::SheetArt {
        name: "ball".into(),
        tiles: vec![0xFF; 2 * 16],
        width: 8,
        height: 16,
        frames: vec![vec![ldh_ir::lir::ArtObject {
            dx: 0,
            dy: 0,
            tile: 0,
            flip_x: false,
            flip_y: false,
        }]],
    }];
    if let Some(bad) = every_frame_with("rv187busy", src, 90, &art) {
        assert!(bad.is_empty(), "rv187busy:\n{}", bad.join("\n"));
    }
}

/// Bands that read built-ins the checker allows in a band (`ticks`, the
/// camera), which the fill must refill every tick.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv187_bands_reading_ticks_and_the_camera_agree() {
    let src = r#"game B { target: dmg, edition: 1 }
let WAVE: u8[32] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 7, 6, 5, 4, 3, 2, 1, 0, 255, 254, 253, 252, 251, 250, 249, 248, 249, 250, 251, 252, 253, 254, 255]
var t: u8 = 0
raster a scroll.x {
  lines 0..8: (ticks & 255) as u8
  lines 16..24: camera.x as u8
  lines 24..60: WAVE[(line +% ((ticks & 255) as u8)) & 31]
}
scene Main {
  raster a
  loop { t +%= 1; camera.x += 2; yield }
}
start Main
"#;
    frames_agree("rv187builtin", src, 60);
}

/// A band that reads `loading` across a seamless change: the interpreter
/// moves the change on in phase 6, the ROM at the next tick's start
/// (seamless.asm), so a fill in phase 6 may read a different `loading`.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv187_a_band_reading_loading_agrees() {
    let src = r#"game B { target: dmg, edition: 1 }
var t: u8 = 0
raster a scroll.x {
  lines 0..144: if loading { 40 } else { 4 }
}
scene A {
  raster a
  text "A" at (1, 1) on bg
  repeat 4 { t +%= 1; yield }
  goto C seamless
}
scene C {
  raster a
  text "C" at (1, 1) on bg
  repeat 4 { t +%= 1; yield }
  goto A seamless
}
start A
"#;
    frames_agree("rv187loading", src, 80);
}

/// A band that reads `loading`, compared at exact ticks around each
/// seamless change (the goto runs in tick 5, 10, ...). Review rv187 read
/// this as F2, `loading` a tick late on the ROM; it was the comparison's
/// sampling: these ticks end in VBlank, past the take of the frame drawn
/// next, and raster_rom.rs ▸ lines_differ now reads the frame after it.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv187_a_band_reading_loading_agrees_at_each_tick() {
    let src = r#"game B { target: dmg, edition: 1 }
var t: u8 = 0
raster a scroll.x {
  lines 0..144: if loading { 40 } else { 4 }
}
scene A {
  raster a
  text "A" at (1, 1) on bg
  repeat 4 { t +%= 1; yield }
  goto C seamless
}
scene C {
  raster a
  text "C" at (1, 1) on bg
  repeat 4 { t +%= 1; yield }
  goto A seamless
}
start A
"#;
    if let Some(d) =
        crate::raster_rom::lines_differ("rv187loadx", src, &[4, 5, 6, 7, 8, 9, 10, 11, 12])
    {
        assert!(d.is_empty(), "{}", d.join("\n"));
    }
}

/// Leaf pRCUTB, checking rv187's suspicion: RasterFrame runs in the
/// VBlank before the budgeted drain, which S3 sized (B = 170) to end by
/// line 0's mode 3 with only the STAT work S3 had (about 25 M) before it.
/// A band's head costs more, so a full drain beside bands by line from
/// line 0 runs into line 0's drawing, and its HBlank interrupts wait
/// behind it: on SameBoy the drain's end marker landed at 1,286 M after
/// line 144 began, line 0's drawing starting at 1,160 M, and line 1 was
/// drawn with line 0's scroll on every frame that drained in full. Red
/// until leaf o54ZhL moved the take's work out of the VBlank (patterns.md
/// Errata 328).
#[test]
fn prcutb_a_full_drain_beside_bands_from_line_0_agrees() {
    let src = r#"game D { target: dmg, edition: 1 }
sprite ball 8x8 (dot)
let WAVE: u8[32] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 7, 6, 5, 4, 3, 2, 1, 0, 255, 254, 253, 252, 251, 250, 249, 248, 249, 250, 251, 252, 253, 254, 255]
var t: u8 = 0
raster a scroll.x {
  lines 0..144: WAVE[(line +% t) & 31]
}
raster b scroll.y {
  lines 0..144: WAVE[line & 31]
}
actor Ball 8x8 sprite ball {}
pool balls: Ball[10]
scene Main {
  raster a
  raster b
  for k in 0..10 { spawn Ball(pos: ((k as px) * 12 + 8, 48)) in balls }
  loop {
    t +%= 1
    text "ABCDEFGHIJKLMNOPQRST" at (0, 2) on bg
    text "ABCDEFGHIJKLMNOPQRST" at (0, 3) on bg
    text "ABCDEFGHIJKLMNOPQRST" at (0, 4) on bg
    text "ABCDEFGHIJKLMNOPQRST" at (0, 5) on bg
    text "ABCDEFGHIJKLMNOPQRST" at (0, 6) on bg
    text "ABCDEFGHIJKLMNOPQRST" at (0, 7) on bg
    yield
  }
}
start Main
"#;
    let art = vec![ldh_ir::lir::SheetArt {
        name: "ball".into(),
        tiles: vec![0xFF; 2 * 16],
        width: 8,
        height: 16,
        frames: vec![vec![ldh_ir::lir::ArtObject {
            dx: 0,
            dy: 0,
            tile: 0,
            flip_x: false,
            flip_y: false,
        }]],
    }];
    if let Some(bad) = every_frame_with("prcutbdrain", src, 60, &art) {
        assert!(bad.is_empty(), "prcutbdrain:\n{}", bad.join("\n"));
    }
}
