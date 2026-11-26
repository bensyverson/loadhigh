//! Leaf o54ZhL (patterns.md Errata 303, 312 and 328): a drain of the
//! whole budget beside bands by line from line 0. Every tick queues one
//! group of exactly B = 170 units (its header's 8, six rows of 20
//! characters at 25 each, a text of 7 at 12), so every frame taken drains
//! in full, and line 0's HBlank handler must still write line 1's scroll
//! before line 1 is drawn (06 ▸ VBlank handler). The worst case adds a
//! top HUD (HudShow ahead of the drain, its split in the schedule) and a
//! fade (its palettes ahead of the drain). The lag-frame cases hold the
//! frames that publish nothing beside the same bands: one whose tick
//! overruns, one whose append blocks and asks for a drain.

use crate::drawn_frames::every_frame_with;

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

/// Bands by line from line 0 on both axes, ten objects, the scene's
/// `settings` and its loop's `body` after `t +%= 1`; `rest` after it.
fn source(settings: &str, body: &str, rest: &str) -> String {
    format!(
        r#"game D {{ target: dmg, edition: 1 }}
sprite ball 8x8 (dot)
{WAVE}
var t: u8 = 0
var i: u16 = 0
raster a scroll.x {{
  lines 0..144: WAVE[(line +% t) & 31]
}}
raster b scroll.y {{
  lines 0..144: WAVE[line & 31]
}}
actor Ball 8x8 sprite ball {{}}
pool balls: Ball[10]
scene Main {{
{settings}  raster a
  raster b
  for k in 0..10 {{ spawn Ball(pos: ((k as px) * 12 + 8, 48)) in balls }}
  loop {{
    t +%= 1
{body}    yield
  }}
}}
{rest}start Main
"#
    )
}

/// Six rows of 20 and a text of 7: with the group's header, 170 units.
const WHOLE_BUDGET: &str = r#"    text "ABCDEFGHIJKLMNOPQRST" at (0, 2) on bg
    text "ABCDEFGHIJKLMNOPQRST" at (0, 3) on bg
    text "ABCDEFGHIJKLMNOPQRST" at (0, 4) on bg
    text "ABCDEFGHIJKLMNOPQRST" at (0, 5) on bg
    text "ABCDEFGHIJKLMNOPQRST" at (0, 6) on bg
    text "ABCDEFGHIJKLMNOPQRST" at (0, 7) on bg
    text "ABCDEFG" at (0, 8) on bg
"#;

const HUD: &str = "  hud top 1\n  text \"HUD\" at (0, 0) on fixed\n";

/// A scene no tick reaches whose `cut fade` puts the fade's palette step
/// in every VBlank ahead of the drain.
const FADE: &str = "scene Other {\n  cut fade 3 { goto Main }\n}\n";

fn emitted(source: &str) -> String {
    let parses = vec![ldh_syntax::check("fd.ldh", source)];
    let checked = ldh_check::check(&parses);
    let lir = crate::built_roms::optimized(
        ldh_lower::lower_with_art(&checked, &ball_art()).expect("lowers"),
    );
    ldh_gb::emit(&lir).expect("emits")
}

fn frames_agree(name: &str, source: &str, frames: u32) {
    if let Some(bad) = every_frame_with(name, source, frames, &ball_art()) {
        assert!(bad.is_empty(), "{name}:\n{}", bad.join("\n"));
    }
}

/// The group each tick queues is the whole budget, so each drain is one.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_the_probes_queue_the_whole_budget_each_tick() {
    let asm = emitted(&source(HUD, WHOLE_BUDGET, FADE));
    assert!(asm.contains("DEF DRAIN_B EQU 170"));
    assert!(asm.contains("DEF GROUP_CHARGE EQU 8"));
    assert!(asm.contains("DEF DRAIN_E EQU 5"));
    for flag in ["RASTER_X", "RASTER_Y", "HUD", "FADE", "SPRITES"] {
        assert!(asm.contains(&format!("DEF {flag} EQU 1")), "{flag}");
    }
}

/// Bands alone, every frame draining 170 units.
#[test]
fn a_drain_of_the_whole_budget_beside_bands_from_line_0_agrees() {
    frames_agree("fd-bands", &source("", WHOLE_BUDGET, ""), 60);
}

/// The worst case: a top HUD and a fade beside the bands.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_drain_of_the_whole_budget_beside_bands_a_hud_and_a_fade_agrees() {
    frames_agree("fd-worst", &source(HUD, WHOLE_BUDGET, FADE), 60);
}

/// Every fourth tick overruns its frame: the lag frame after shows the
/// last frame's bands and window again, armed from line 0. A short text,
/// so the frames taken drain little.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_lag_frame_beside_bands_from_line_0_agrees() {
    let body = "    text \"LAG\" at (0, 2) on bg\n    if t & 3 == 0 {\n      i = 0\n      while i < 700 max 2000 { i += 1 }\n    }\n";
    frames_agree("fd-lag", &source(HUD, body, ""), 80);
}

/// Each tick queues twice the budget (in an `allow tear` block), more
/// than a drain lands, so the ring fills and an append blocks: the frames
/// that publish nothing drain for it, beside the bands, and show the last
/// frame's bands again.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_blocked_drain_beside_bands_from_line_0_agrees() {
    let body = format!("    allow tear {{\n{WHOLE_BUDGET}{WHOLE_BUDGET}    }}\n");
    frames_agree("fd-blocked", &source("", &body, ""), 80);
}
