//! Leaf s8iaXZ: the raster target `show` on the ROM (04 §7 ▸ The `show`
//! target; 05 Revision 1555 and 1790). A line a band blanks has LCDC's
//! background-and-window bit and object bit clear, the blank color being
//! the palette's index 0, and a band that shows every line costs the
//! scene nothing (its head stages the idle schedule). Each case holds the
//! ROM to the interpreter pixel for pixel on a still screen
//! (window_screens.rs), and on every frame drawn for a moving veil
//! (drawn_frames.rs: the LCDC bits each line is drawn with).

use gbcli_protocol::{Op, RunArgs};
use ldh_ir::lir::{ArtObject, SheetArt};
use ldh_oracle::gbcli::Serve;

use crate::built_roms::build;
use crate::drawn_frames::every_frame_with;
use crate::rv114_probes::{must_agree, ticks};
use crate::support::{gbcli, workdir};
use crate::window_screens::{screen_differences, screen_differences_with};

/// Text on the background in every row of the screen, and `fixed` rows on
/// the window's layer.
fn texts(fixed: &[u8]) -> String {
    let mut body = String::new();
    for &r in fixed {
        body.push_str(&format!("  text \"F{r}AB\" at (1, {r}) on fixed\n"));
    }
    for r in 0..18 {
        body.push_str(&format!("  text \"B{r}XYZ\" at (6, {r}) on bg\n"));
    }
    body
}

/// A scene with `settings`, the bands, and `script` before its loop.
fn program(bands: &str, settings: &str, fixed: &[u8], script: &str) -> String {
    format!(
        "game W {{ target: dmg, edition: 1 }}\nuse std.wipes\nlet WAVE: u8[32] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 7, 6, 5, 4, 3, 2, 1, 0, 255, 254, 253, 252, 251, 250, 249, 248, 249, 250, 251, 252, 253, 254, 255]\nvar veil: u8 = 0\n{bands}\nscene S {{\n{settings}\n{}{script}  loop {{ yield }}\n}}\nstart S\n",
        texts(fixed)
    )
}

fn screens_agree(name: &str, source: &str, at: &[u32]) {
    for &t in at {
        let Some(d) = screen_differences(&format!("{name}-{t}"), source, t) else {
            return;
        };
        assert!(d.is_empty(), "{name} after {t} ticks:\n{}", d.join("\n"));
    }
}

/// A veil shut at tick 3, open again at tick 12 (every line shown: the
/// idle schedule), shut at tick 20; sampled in each stage, away from the
/// ticks that change it.
const VEIL_SCRIPT: &str = "  wait 3\n  veil = 255\n  wait 9\n  veil = 0\n  wait 8\n  veil = 120\n";

/// A wipe row by row (`std.wipes`' SHUTTER by tile row) as the veil
/// closes, opens (the band shows every line: the idle schedule) and
/// stops halfway.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_wipe_by_line_shows_as_the_interpreters() {
    let src = program(
        "raster curtain show {\n  lines 8..144: wipes.SHUTTER[line >> 3] >= veil\n}",
        "  raster curtain",
        &[],
        VEIL_SCRIPT,
    );
    screens_agree("show-wipe", &src, &[2, 6, 16, 26]);
}

/// A band true on some lines: fixed stretches that are false, one that
/// follows a variable, and a stretch by line, with lines no band names
/// between them. The glyphs' ink is in the top three lines of each tile
/// row, so a pattern by line has to blank one of them and show another to
/// tell a handler that stops writing from one that does.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_band_true_on_some_lines_shows_as_the_interpreters() {
    let src = program(
        "raster bars show {\n  lines 16..40: false\n  lines 56..60: veil == 0\n  lines 80..120: (line & 7) != 1\n  lines 130..131: false\n}",
        "  raster bars",
        &[],
        "  wait 3\n  veil = 1\n  wait 9\n  veil = 0\n",
    );
    screens_agree("show-bars", &src, &[2, 6, 16]);
    must_agree("show-bars-trace", &src, &ticks(24));
}

/// Two bands on `show` whose lines do not overlap, one of them a
/// one-line stretch by line.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_two_show_bands_agree() {
    let src = program(
        "raster top show {\n  lines 0..40: wipes.ROLL[line >> 3] >= veil\n}\nraster low show {\n  lines 96..97: veil < 100\n  lines 97..144: wipes.BLINDS[line & 7] >= veil\n}",
        "  raster top\n  raster low",
        &[],
        "  wait 3\n  veil = 255\n  wait 9\n  veil = 0\n  wait 8\n  veil = 40\n",
    );
    screens_agree("show-two", &src, &[6, 16, 26]);
}

/// `show` beside `scroll.x`, then `scroll.y` by line: the handlers that
/// write two registers a line (all three are refused, ldh-lower raster.rs).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_show_beside_scroll_bands_by_line_shows_as_the_interpreters() {
    for (name, scroll) in [
        (
            "show-x",
            "raster w scroll.x {\n  lines 8..144: WAVE[line & 31]\n}",
        ),
        (
            "show-y",
            "raster w scroll.y {\n  lines 8..144: WAVE[line & 31]\n}",
        ),
    ] {
        let both = "  raster curtain\n  raster w";
        let src = program(
            &format!(
                "{scroll}\nraster curtain show {{\n  lines 8..144: wipes.SHUTTER[line >> 3] >= veil\n}}"
            ),
            both,
            &[],
            VEIL_SCRIPT,
        );
        screens_agree(name, &src, &[6, 16, 26]);
    }
}

/// A top HUD, its overlay and a `messages` box beside a `show` band: the
/// window's splits and the band's writes share LCDC, and a blank line
/// hides the window.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_show_beside_a_hud_shows_as_the_interpreters() {
    let src = program(
        "raster curtain show {\n  lines 0..144: wipes.SHUTTER[line >> 3] >= veil\n}",
        "  hud top 2 overlay 9..11\n  raster curtain",
        &[0, 1, 9, 10],
        VEIL_SCRIPT,
    );
    screens_agree("show-hud", &src, &[2, 6, 16, 26]);
    let bottom = program(
        "raster curtain show {\n  lines 40..144: wipes.SHUTTER[line >> 3] >= veil\n}",
        "  hud bottom 2\n  messages rows 2 at row 12\n  raster curtain",
        &[12, 13, 16, 17],
        VEIL_SCRIPT,
    );
    screens_agree("show-hud-bottom", &bottom, &[6, 16, 26]);
}

/// The blank color is the palette's index 0: under `bg.pal` inverted
/// (BGP $1B) a blank line is black on both sides.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_blank_line_is_the_palettes_index_0_on_both() {
    let src = program(
        "palette inverted (black, darkgray, lightgray, white)\nraster curtain show {\n  lines 8..144: wipes.SHUTTER[line >> 3] >= veil\n}",
        "  raster curtain",
        &[],
        "  bg.pal = inverted\n  wait 3\n  veil = 120\n",
    );
    let Some(d) = screen_differences_with("show-pal", &src, 8, &[("inverted", 0x1B)]) else {
        return;
    };
    assert!(d.is_empty(), "show-pal:\n{}", d.join("\n"));
}

fn ball_art() -> Vec<SheetArt> {
    vec![SheetArt {
        name: "ball".into(),
        tiles: vec![0xFF; 2 * 16],
        width: 8,
        height: 16,
        frames: vec![vec![ArtObject {
            dx: 0,
            dy: 0,
            tile: 0,
            flip_x: false,
            flip_y: false,
        }]],
    }]
}

/// Every frame the ROM draws while a veil closes and opens each 16 ticks
/// is some tick's picture, a blank line's window and objects off too:
/// the veil moving every tick, ten objects across the lines, a tick that
/// overruns its frame now and then.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_moving_veil_over_objects_agrees_on_every_frame() {
    let src = r#"game W { target: dmg, edition: 1 }
use std.wipes
sprite ball 8x8 (dot)
var veil: u8 = 0
var up: bool = true
var i: u16 = 0
raster curtain show {
  lines 8..128: wipes.SHUTTER[line >> 3] >= veil
}
raster bar show {
  lines 130..134: false
}
actor Ball 8x8 sprite ball {}
pool balls: Ball[10]
scene S {
  hud top 1
  raster curtain
  raster bar
  text "HUD" at (0, 0) on fixed
  for k in 0..10 { spawn Ball(pos: ((k as px) * 12 + 8, 12 + (k as px) * 12)) in balls }
  loop {
    if up { veil +|= 17 } else { veil -|= 17 }
    if veil == 255 { up = false }
    if veil == 0 { up = true }
    if veil == 85 {
      i = 0
      while i < 900 max 1000 { i += 1 }
    }
    yield
  }
}
start S
"#;
    if let Some(bad) = every_frame_with("show-moving", src, 110, &ball_art()) {
        assert!(bad.is_empty(), "show-moving:\n{}", bad.join("\n"));
    }
}

/// The same veil beside `scroll.x` by line and a window: every frame.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_moving_veil_beside_a_scroll_band_agrees_on_every_frame() {
    let src = r#"game W { target: dmg, edition: 1 }
use std.wipes
let WAVE: u8[32] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 7, 6, 5, 4, 3, 2, 1, 0, 255, 254, 253, 252, 251, 250, 249, 248, 249, 250, 251, 252, 253, 254, 255]
var veil: u8 = 0
var up: bool = true
var t: u8 = 0
raster curtain show {
  lines 16..140: wipes.SHUTTER[line >> 3] >= veil
}
raster water scroll.x {
  lines 8..144: WAVE[(line +% t) & 31]
}
scene S {
  hud top 1
  raster curtain
  raster water
  text "HUD" at (0, 0) on fixed
  text "WAVES" at (4, 6) on bg
  loop {
    t +%= 1
    if up { veil +|= 15 } else { veil -|= 15 }
    if veil == 255 { up = false }
    if veil == 0 { up = true }
    yield
  }
}
start S
"#;
    if let Some(bad) = every_frame_with("show-moving-x", src, 100, &[]) {
        assert!(bad.is_empty(), "show-moving-x:\n{}", bad.join("\n"));
    }
}

/// The LCDC writes the ROM makes over `frames` frames from power-on; None
/// without gbcli.
fn lcdc_writes(name: &str, source: &str, frames: u32) -> Option<usize> {
    let bin = gbcli()?;
    let parses = vec![ldh_syntax::check(&format!("{name}.ldh"), source)];
    let checked = ldh_check::check(&parses);
    let lir = crate::built_roms::optimized(ldh_lower::lower(&checked).expect("lowers"));
    let asm = ldh_gb::emit(&lir).expect("emits");
    let work = workdir("show-rom", name);
    let rom = build(&bin, &work, name, &asm)?;
    let mut serve = Serve::start(&bin, &work, Some((name, &rom))).unwrap();
    let body = serve
        .call(Op::Run(RunArgs {
            frames: Some(frames.into()),
            raster: true,
            ..RunArgs::default()
        }))
        .unwrap();
    let made = body.raster.expect("a raster timeline");
    Some(
        made.rows
            .iter()
            .flat_map(|r| &r.writes)
            .filter(|w| w.reg == "rLCDC")
            .count(),
    )
}

/// A band that shows every line costs the scene nothing (05 Revision
/// 1555's second condition): its frames run the idle schedule, so the
/// only LCDC write a frame sees is the VBlank's own, line 0's. The same
/// band shut writes a line, so the count means what it says.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_band_that_shows_every_line_writes_nothing_per_line() {
    let src = |veil: u8| {
        format!(
            "game W {{ target: dmg, edition: 1 }}\nuse std.wipes\nvar veil: u8 = {veil}\nraster curtain show {{\n  lines 8..144: wipes.SHUTTER[line >> 3] >= veil\n}}\nscene S {{\n  raster curtain\n  text \"HI\" at (2, 2) on bg\n  loop {{ yield }}\n}}\nstart S\n"
        )
    };
    let (Some(open), Some(shut)) = (
        lcdc_writes("show-open", &src(0), 40),
        lcdc_writes("show-shut", &src(255), 40),
    ) else {
        return;
    };
    eprintln!("LCDC writes in 40 frames: open {open}, shut {shut}");
    assert!(
        open <= 2 * 40,
        "an open veil wrote LCDC {open} times in 40 frames"
    );
    assert!(
        shut > 100 * 20,
        "a shut veil wrote LCDC {shut} times in 40 frames"
    );
}

/// Errata 303's shape with a `show` band: every tick queues the whole
/// drain budget (170 units), a top HUD and a scroll band run from line 0
/// under ten objects, and the veil blanks lines 0 to 6 on some frames. The
/// VBlank's extra LCDC write and the head's extra fields leave line 0's
/// HBlank its handler, and the HUD's split entry (after the stretch by
/// line that ends at it) its HBlank.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_full_drain_beside_a_show_band_from_line_0_agrees() {
    for (name, scroll, target) in [
        ("show-drain-x", "scroll.x", "WAVE[(line +% t) & 31]"),
        ("show-drain-y", "scroll.y", "WAVE[line & 31]"),
    ] {
        let src = format!(
            r#"game D {{ target: dmg, edition: 1 }}
use std.wipes
sprite ball 8x8 (dot)
let WAVE: u8[32] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 7, 6, 5, 4, 3, 2, 1, 0, 255, 254, 253, 252, 251, 250, 249, 248, 249, 250, 251, 252, 253, 254, 255]
var t: u8 = 0
var veil: u8 = 0
raster curtain show {{
  lines 0..144: wipes.SHUTTER[line >> 3] >= veil && (line & 7) != 7
}}
raster a {scroll} {{
  lines 0..144: {target}
}}
actor Ball 8x8 sprite ball {{}}
pool balls: Ball[10]
scene Main {{
  hud top 1
  raster curtain
  raster a
  text "HUD" at (0, 0) on fixed
  for k in 0..10 {{ spawn Ball(pos: ((k as px) * 12 + 8, 48)) in balls }}
  loop {{
    t +%= 1
    veil = (t & 7) * 31
    text "ABCDEFGHIJKLMNOPQRST" at (0, 2) on bg
    text "ABCDEFGHIJKLMNOPQRST" at (0, 3) on bg
    text "ABCDEFGHIJKLMNOPQRST" at (0, 4) on bg
    text "ABCDEFGHIJKLMNOPQRST" at (0, 5) on bg
    text "ABCDEFGHIJKLMNOPQRST" at (0, 6) on bg
    text "ABCDEFGHIJKLMNOPQRST" at (0, 7) on bg
    text "ABCDEFG" at (0, 8) on bg
    yield
  }}
}}
start Main
"#
        );
        if let Some(bad) = every_frame_with(name, &src, 60, &ball_art()) {
            assert!(bad.is_empty(), "{name}:\n{}", bad.join("\n"));
        }
    }
}

/// Four scenes: a `show` band only (B), a HUD only (H), a band, a HUD and
/// a scroll band (X), none (N), visited B H X N B X H N X B N H B, so every
/// ordered pair is a goto, each after a tick that overruns its frame;
/// `how` is `seamless` or empty (a cut). The veil stands half shut in each
/// show scene, so the picture always has blank lines.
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
        "game Tour {{ target: dmg, edition: 1 }}\nuse std.wipes\nlet WAVE: u8[32] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 7, 6, 5, 4, 3, 2, 1, 0, 255, 254, 253, 252, 251, 250, 249, 248, 249, 250, 251, 252, 253, 254, 255]\nvar t: u8 = 0\nvar i: u16 = 0\nvar step: u8 = 0\nvar veil: u8 = 120\nraster curtain show {{\n  lines 8..144: wipes.SHUTTER[line >> 3] >= veil\n}}\nraster wx scroll.x {{\n  lines 16..100: WAVE[(line +% t) & 31]\n}}\n{}{}{}{}start B\n",
        scene("B", "  raster curtain\n"),
        scene(
            "H",
            "  hud top 1\n  messages rows 2 at row 14\n  text \"H\" at (0, 0) on fixed\n"
        ),
        scene(
            "X",
            "  hud top 2 overlay 12..13\n  raster curtain\n  raster wx\n  text \"X\" at (0, 0) on fixed\n"
        ),
        scene("N", ""),
    )
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_seamless_gotos_between_show_and_other_scenes_agree_on_every_frame() {
    if let Some(bad) = every_frame_with("show-seam", &tour("seamless"), 150, &[]) {
        assert!(bad.is_empty(), "show-seam:\n{}", bad.join("\n"));
    }
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_cut_gotos_between_show_and_other_scenes_agree_on_every_frame() {
    if let Some(bad) = every_frame_with("show-cut", &tour(""), 200, &[]) {
        assert!(bad.is_empty(), "show-cut:\n{}", bad.join("\n"));
    }
}

/// The example `ldh help std wipes` prints, its one `ldh` block.
fn wipes_example() -> String {
    let page = include_str!("../../../ldh-help/text/std/wipes.md");
    let start = page.find("```ldh\n").expect("an ldh block") + "```ldh\n".len();
    let end = start + page[start..].find("```").expect("its end");
    page[start..end].to_owned()
}

/// The criterion: the example `ldh help std wipes` prints builds to a ROM
/// and agrees with the interpreter, on the trace and on every frame drawn
/// as its veil opens row by row and the band comes to show every line.
#[test]
fn the_wipes_help_example_builds_and_agrees() {
    let src = wipes_example();
    must_agree("show-example", &src, &ticks(60));
    if let Some(bad) = every_frame_with("show-example-frames", &src, 60, &[]) {
        assert!(bad.is_empty(), "show-example:\n{}", bad.join("\n"));
    }
}
