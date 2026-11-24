//! Leaf Z0fLkr (rulings ▸ Hundred-nineteenth round 1): raster bands and a
//! HUD (the window: `hud` and `messages` boxes) on one STAT schedule. A
//! scene with both builds; the bands write on every line they name, under
//! the window too, and a HUD split lands on its line ahead of that line's
//! band write. Each case holds the ROM to the interpreter on the trace and
//! on every frame drawn, scroll and window together (drawn_frames.rs), and
//! the still cases pixel for pixel (window_screens.rs). Also here: the
//! window's scene moves with the frame taken (a lag frame after a seamless
//! goto between HUD scenes), and a full drain beside a HUD and bands from
//! line 0.

use crate::drawn_frames::every_frame_with;
use crate::rv114_probes::{must_agree, ticks};
use crate::window_screens::screen_differences;

const WAVE: &str = "let WAVE: u8[32] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 7, 6, 5, 4, 3, 2, 1, 0, 255, 254, 253, 252, 251, 250, 249, 248, 249, 250, 251, 252, 253, 254, 255]";

fn ball_art() -> Vec<ldh_ir::lir::SheetArt> {
    vec![ldh_ir::lir::SheetArt {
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
    }]
}

fn frames_agree(name: &str, source: &str, frames: u32, art: &[ldh_ir::lir::SheetArt]) {
    if art.is_empty() {
        must_agree(name, source, &ticks(60));
    }
    if let Some(bad) = every_frame_with(name, source, frames, art) {
        assert!(bad.is_empty(), "{name}:\n{}", bad.join("\n"));
    }
}

fn screens_agree(name: &str, source: &str, at: &[u32]) {
    for &t in at {
        let Some(d) = screen_differences(&format!("{name}-{t}"), source, t) else {
            return;
        };
        assert!(d.is_empty(), "{name} after {t} ticks:\n{}", d.join("\n"));
    }
}

/// One still scene: `settings`, text on the fixed layer in `fixed` rows
/// and on the background in every fourth row.
fn still(settings: &str, bands: &str, fixed: &[u8]) -> String {
    let mut body = String::new();
    for &r in fixed {
        body.push_str(&format!("  text \"F{r}AB\" at (1, {r}) on fixed\n"));
    }
    for r in (0..18).step_by(2) {
        body.push_str(&format!("  text \"B{r}XYZ\" at (6, {r}) on bg\n"));
    }
    format!(
        "game W {{ target: dmg, edition: 1 }}\n{WAVE}\n{bands}\nscene S {{\n{settings}\n{body}  loop {{ yield }}\n}}\nstart S\n"
    )
}

/// A top HUD and its overlay over bands on both axes: by line through
/// the HUD's split (line 15) and the overlay's (71 and 87), a fixed
/// stretch starting on the line after the split, and lines no band names.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_top_hud_over_bands_shows_as_the_interpreters() {
    let src = still(
        "  hud top 2 overlay 9..11\n  raster wx\n  raster wy",
        "raster wx scroll.x {\n  lines 0..144: WAVE[line & 31]\n}\nraster wy scroll.y {\n  lines 16..24: 5\n  lines 24..80: WAVE[(line +% 7) & 31]\n  lines 87..88: 3\n}",
        &[0, 1, 9, 10],
    );
    screens_agree("rh-top", &src, &[3]);
    must_agree("rh-top-trace", &src, &ticks(6));
}

/// A bottom HUD and a `messages` box above it, under a band by line that
/// ends inside the box and a fixed one that starts inside it.
#[test]
fn a_bottom_hud_and_messages_over_bands_show_as_the_interpreters() {
    let src = still(
        "  hud bottom 2\n  messages rows 2 at row 12\n  raster wx",
        "raster wx scroll.x {\n  lines 40..100: WAVE[line & 31]\n  lines 100..140: 6\n}",
        &[12, 13, 16, 17],
    );
    screens_agree("rh-bottom", &src, &[3]);
}

/// Both in one scene, the bands moving every tick and the ticks
/// overrunning every fourth frame: every frame agrees.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_bands_and_a_hud_in_one_scene_agree_on_every_frame() {
    let src = format!(
        r#"game B {{ target: dmg, edition: 1 }}
{WAVE}
var t: u8 = 0
var i: u16 = 0
raster wx scroll.x {{
  lines 0..12: t
  lines 12..40: WAVE[(line +% t) & 31]
  lines 40..41: 9
  lines 41..120: WAVE[line & 31] +% t
}}
raster wy scroll.y {{
  lines 14..16: WAVE[(line +% t) & 31]
  lines 16..17: t
  lines 70..90: WAVE[(line +% t) & 31]
}}
scene Main {{
  hud top 2 overlay 9..11
  raster wx
  raster wy
  text "HUD" at (0, 0) on fixed
  text "BANDS" at (2, 4) on bg
  loop {{
    t +%= 1
    if t & 3 == 0 {{
      i = 0
      while i < 900 max 1000 {{ i += 1 }}
    }}
    yield
  }}
}}
start Main
"#
    );
    frames_agree("rh-one", &src, 90, &[]);
}

/// Both in one scene under ten objects on the split's lines and a main
/// loop that never sleeps: the split and the band writes land in HBlank.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_bands_and_a_hud_under_ten_objects_land_in_hblank() {
    let src = format!(
        r#"game Busy {{ target: dmg, edition: 1 }}
sprite ball 8x8 (dot)
{WAVE}
var t: u8 = 0
var i: u16 = 0
raster a scroll.x {{
  lines 0..144: WAVE[(line +% t) & 31]
}}
raster b scroll.y {{
  lines 8..24: WAVE[(line +% t) & 31]
}}
actor Ball 8x8 sprite ball {{}}
pool balls: Ball[10]
scene Main {{
  hud top 2
  raster a
  raster b
  text "HUD" at (0, 0) on fixed
  for k in 0..10 {{ spawn Ball(pos: ((k as px) * 12 + 8, 12)) in balls }}
  loop {{
    t +%= 1
    i = 0
    while i < 3000 max 4000 {{ i += 1 }}
    yield
  }}
}}
start Main
"#
    );
    frames_agree("rh-busy", &src, 90, &ball_art());
}

/// Four scenes: bands only (B), a HUD only (H), both (X), neither (N),
/// visited B H X N B X H N X B N H B, so every ordered pair is a goto,
/// each after a tick that overruns its frame; `how` is `seamless` or
/// empty (a cut).
fn tour(how: &str) -> String {
    const ORDER: [&str; 13] = [
        "B", "H", "X", "N", "B", "X", "H", "N", "X", "B", "N", "H", "B",
    ];
    let goto = {
        let mut s = String::from("  step += 1\n");
        for (k, to) in ORDER.iter().enumerate().skip(1) {
            s.push_str(&format!("  if step == {k} {{ goto {to} {how} }}\n"));
        }
        s.push_str(&format!("  goto B {how}\n"));
        s
    };
    let scene = |name: &str, settings: &str| {
        format!(
            "scene {name} {{\n{settings}  text \"{name}\" at (1, 4) on bg\n  repeat 4 {{ t +%= 1; yield }}\n  i = 0\n  while i < 700 max 2000 {{ i += 1 }}\n{goto}}}\n"
        )
    };
    format!(
        "game Tour {{ target: dmg, edition: 1 }}\n{WAVE}\nvar t: u8 = 0\nvar i: u16 = 0\nvar step: u8 = 0\nraster wb scroll.x {{\n  lines 0..72: WAVE[(line +% t) & 31] +% 40\n  lines 72..144: 100\n}}\nraster wx scroll.y {{\n  lines 8..30: WAVE[(line +% t) & 31]\n  lines 120..144: t\n}}\n{}{}{}{}start B\n",
        scene("B", "  raster wb\n"),
        scene(
            "H",
            "  hud top 1\n  messages rows 2 at row 14\n  text \"H\" at (0, 0) on fixed\n"
        ),
        scene(
            "X",
            "  hud top 2 overlay 12..13\n  raster wb\n  raster wx\n  text \"X\" at (0, 0) on fixed\n"
        ),
        scene("N", ""),
    )
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_seamless_gotos_between_every_pair_agree_on_every_frame() {
    frames_agree("rh-seam", &tour("seamless"), 150, &[]);
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_cut_gotos_between_every_pair_agree_on_every_frame() {
    frames_agree("rh-cut", &tour(""), 200, &[]);
}

/// Review rv187 F1's shape for the window: a seamless goto between two
/// HUD scenes whose windows differ, from a tick that overruns its frame
/// and into a scene whose first tick overruns.
/// The lag frame must show the last frame's window again, not the new
/// scene's over the old frame.
#[test]
fn a_lag_frame_after_a_seamless_goto_between_hud_scenes_shows_the_last_window() {
    let src = r#"game H { target: dmg, edition: 1 }
var t: u8 = 0
var i: u16 = 0
scene A {
  hud top 1
  text "A" at (0, 0) on fixed
  i = 0
  while i < 700 max 2000 { i += 1 }
  text "A" at (1, 4) on bg
  repeat 4 { t +%= 1; yield }
  i = 0
  while i < 700 max 2000 { i += 1 }
  goto B seamless
}
scene B {
  hud bottom 3
  text "B" at (0, 15) on fixed
  i = 0
  while i < 700 max 2000 { i += 1 }
  text "B" at (1, 4) on bg
  repeat 4 { t +%= 1; yield }
  i = 0
  while i < 700 max 2000 { i += 1 }
  goto A seamless
}
start A
"#;
    frames_agree("rh-hudseam", src, 80, &[]);
}

/// The same goto between scenes that also show bands, the new scene's
/// fill long enough that the goto's tick overruns its frame after the
/// scene starts (rv187_probes.rs's case): the lag frame shows the last
/// frame's window and bands, both or neither.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_lag_frame_after_a_seamless_goto_between_hud_and_band_scenes_shows_the_last_frame() {
    let src = format!(
        r#"game Bands {{ target: dmg, edition: 1 }}
{WAVE}
var t: u8 = 0
var i: u16 = 0
raster a scroll.x {{
  lines 0..72: WAVE[(line +% t) & 31] +% 40
  lines 72..144: 100
}}
raster b scroll.x {{
  lines 0..144: WAVE[((line +% t) & 31) ^ (WAVE[(line +% 3) & 31] & 31)] +% WAVE[(line +% t +% 9) & 31]
}}
scene A {{
  hud top 1
  raster a
  text "A" at (0, 0) on fixed
  repeat 4 {{ t +%= 1; yield }}
  i = 0
  while i < 700 max 2000 {{ i += 1 }}
  goto B seamless
}}
scene B {{
  hud bottom 3
  raster b
  text "B" at (0, 15) on fixed
  repeat 4 {{ t +%= 1; yield }}
  i = 0
  while i < 700 max 2000 {{ i += 1 }}
  goto A seamless
}}
start A
"#
    );
    frames_agree("rh-bandseam", &src, 80, &[]);
}

/// Errata 303's drain beside bands by line from line 0, with a top HUD:
/// a full drain must still end before the first line's band and window
/// work is due. Red until leaf o54ZhL, as rv187_probes.rs ▸ prcutb_… was
/// (patterns.md Errata 312 and 328): the VBlank's work after the drain
/// left line 0's HBlank handler no time; full_drain.rs drains the whole
/// budget.
#[test]
fn a_full_drain_beside_a_hud_and_bands_from_line_0_agrees() {
    let src = format!(
        r#"game D {{ target: dmg, edition: 1 }}
sprite ball 8x8 (dot)
{WAVE}
var t: u8 = 0
raster a scroll.x {{
  lines 0..144: WAVE[(line +% t) & 31]
}}
raster b scroll.y {{
  lines 0..144: WAVE[line & 31]
}}
actor Ball 8x8 sprite ball {{}}
pool balls: Ball[10]
scene Main {{
  hud top 1
  raster a
  raster b
  text "HUD" at (0, 0) on fixed
  for k in 0..10 {{ spawn Ball(pos: ((k as px) * 12 + 8, 48)) in balls }}
  loop {{
    t +%= 1
    text "ABCDEFGHIJKLMNOPQRST" at (0, 2) on bg
    text "ABCDEFGHIJKLMNOPQRST" at (0, 3) on bg
    text "ABCDEFGHIJKLMNOPQRST" at (0, 4) on bg
    text "ABCDEFGHIJKLMNOPQRST" at (0, 5) on bg
    text "ABCDEFGHIJKLMNOPQRST" at (0, 6) on bg
    text "ABCDEFGHIJKLMNOPQRST" at (0, 7) on bg
    yield
  }}
}}
start Main
"#
    );
    frames_agree("rh-drain", &src, 60, &ball_art());
}

/// A scene with both lowers and emits, and so does a program with a
/// window in one scene and bands in another (the refusals of rv187 F4 and
/// of a scene with both are lifted).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_scene_with_both_and_a_program_with_both_lower_and_emit() {
    let one = still(
        "  hud top 1\n  raster wx",
        "raster wx scroll.x {\n  lines 0..144: WAVE[line & 31]\n}",
        &[0],
    );
    let two = "game HudBand { target: dmg, edition: 1 }\nvar t: u8 = 0\nraster sky scroll.x {\n  lines 16..32: t\n}\nscene A {\n  messages rows 2 at row 10\n  text \"A\" at (0, 10) on fixed\n  repeat 4 { t +%= 1; yield }\n  goto B\n}\nscene B {\n  raster sky\n  loop { t +%= 1; yield }\n}\nstart A\n";
    for src in [one.as_str(), two] {
        let parses = vec![ldh_syntax::check("hudband.ldh", src)];
        let checked = ldh_check::check(&parses);
        let lir = crate::built_roms::optimized(ldh_lower::lower(&checked).expect("lowers"));
        if let Err(e) = ldh_gb::emit(&lir) {
            panic!("{src}\ndoes not emit: {e:?}");
        }
    }
}
