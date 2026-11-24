//! A `show` band by line beside a scroll band, where an entry follows the
//! stretch on a line that carries objects (review rv270 of 67246e8c; 05
//! Revision 1830). Beside `scroll.y` by line the ROM wrote SCY while line
//! 73 (a `hud top 1 overlay 9..11` entry's line, with ten objects on the
//! line before) or line 61 (two abutting show bands) was drawn, so the
//! lowering refuses every stretch with both by line. These cases are the
//! programs it still builds, each every frame against the interpreter's
//! pictures, and the refused ones, which stay refused.

use ldh_ir::lir::{ArtObject, SheetArt};

use crate::drawn_frames::every_frame_with;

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

const WAVE: &str = "let WAVE: u8[32] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 7, 6, 5, 4, 3, 2, 1, 0, 255, 254, 253, 252, 251, 250, 249, 248, 249, 250, 251, 252, 253, 254, 255]";

const SHUTTER: &str = "wipes.SHUTTER[line >> 3] >= veil && (line & 7) != 7";

fn show(name: &str, from: u8, to: u8) -> String {
    format!("raster {name} show {{\n  lines {from}..{to}: {SHUTTER}\n}}\n")
}

fn scroll_y(name: &str, from: u8, to: u8) -> String {
    format!("raster {name} scroll.y {{\n  lines {from}..{to}: WAVE[(line + 3) & 31]\n}}\n")
}

fn scroll_x(name: &str, from: u8, to: u8) -> String {
    format!("raster {name} scroll.x {{\n  lines {from}..{to}: WAVE[(line +% t) & 31]\n}}\n")
}

const TOP_OVERLAY: &str = "  hud top 1 overlay 9..11\n";
const TOP_ONE: &str = "  hud top 1\n";
const FIXED_OVERLAY: &str =
    "  text \"HUD\" at (0, 0) on fixed\n  text \"OVL\" at (0, 9) on fixed\n";
const FIXED_TOP: &str = "  text \"HUD\" at (0, 0) on fixed\n";

/// The leaf's full-drain loop: every tick queues the whole drain budget,
/// ten objects stand on the lines of `ball_y`.
fn program(bands: &str, hud: &str, names: &[&str], fixed: &str, ball_y: u32) -> String {
    let names: String = names.iter().map(|n| format!("  raster {n}\n")).collect();
    format!(
        r#"game D {{ target: dmg, edition: 1 }}
use std.wipes
sprite ball 8x8 (dot)
{WAVE}
var t: u8 = 0
var veil: u8 = 0
{bands}actor Ball 8x8 sprite ball {{}}
pool balls: Ball[10]
scene Main {{
{hud}{names}{fixed}  for k in 0..10 {{ spawn Ball(pos: ((k as px) * 12 + 8, {ball_y})) in balls }}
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
    )
}

/// The refusal's text, or None when the program lowers.
fn refusal(name: &str, src: &str) -> Option<String> {
    let parses = vec![ldh_syntax::check(&format!("{name}.ldh"), src)];
    let checked = ldh_check::check(&parses);
    ldh_lower::lower(&checked).err().map(|e| format!("{e:?}"))
}

/// Review rv270's two shapes and the two that passed by luck: all
/// refused, by the one rule.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_show_by_line_beside_scroll_y_by_line_is_refused() {
    let shapes = [
        // Shape A: the overlay's entry line 71, ten objects on it.
        (
            "ys-overlay",
            program(
                &format!("{}{}", show("curtain", 0, 144), scroll_y("a", 0, 144)),
                TOP_OVERLAY,
                &["curtain", "a"],
                FIXED_OVERLAY,
                64,
            ),
        ),
        // Shape B: two abutting show bands over one scroll band.
        (
            "ys-twoshow",
            program(
                &format!(
                    "{}{}{}",
                    show("curtain", 8, 60),
                    show("curtain2", 60, 144),
                    scroll_y("a", 0, 144)
                ),
                TOP_ONE,
                &["curtain", "curtain2", "a"],
                FIXED_TOP,
                52,
            ),
        ),
        // Passed on the ROM, but nothing cheap says why: refused too.
        (
            "ys-show-to-100",
            program(
                &format!("{}{}", show("curtain", 0, 100), scroll_y("a", 0, 144)),
                TOP_ONE,
                &["curtain", "a"],
                FIXED_TOP,
                92,
            ),
        ),
        (
            "ys-show-to-60",
            program(
                &format!("{}{}", show("curtain", 8, 60), scroll_y("a", 0, 144)),
                TOP_ONE,
                &["curtain", "a"],
                FIXED_TOP,
                52,
            ),
        ),
        (
            "xys",
            program(
                &format!(
                    "{}{}{}",
                    show("curtain", 8, 144),
                    scroll_x("a", 8, 144),
                    scroll_y("b", 8, 144)
                ),
                TOP_ONE,
                &["curtain", "a", "b"],
                FIXED_TOP,
                52,
            ),
        ),
    ];
    for (name, src) in &shapes {
        let text = refusal(&format!("split-{name}"), src);
        assert!(
            text.as_deref()
                .is_some_and(|t| t.contains("scroll.y") && t.contains("show")),
            "{name}: {text:?}"
        );
    }
}

/// What the rule leaves, with objects on the entry lines: `show` beside
/// `scroll.x`, beside a fixed `scroll.y`, abutting `show` bands, and `show`
/// and `scroll.y` by line on lines of their own; every frame agrees.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_the_shows_still_built_agree_on_every_frame_on_the_split_lines() {
    let fixed_y = "raster a scroll.y {\n  lines 0..144: 3\n}\n";
    let cases = [
        (
            "xs-overlay-71",
            program(
                &format!("{}{}", show("curtain", 0, 144), scroll_x("a", 0, 144)),
                TOP_OVERLAY,
                &["curtain", "a"],
                FIXED_OVERLAY,
                64,
            ),
        ),
        (
            "xs-overlay-95",
            program(
                &format!("{}{}", show("curtain", 0, 144), scroll_x("a", 0, 144)),
                TOP_OVERLAY,
                &["curtain", "a"],
                FIXED_OVERLAY,
                88,
            ),
        ),
        (
            "xs-twoshow-59",
            program(
                &format!(
                    "{}{}{}",
                    show("curtain", 8, 60),
                    show("curtain2", 60, 144),
                    scroll_x("a", 0, 144)
                ),
                TOP_ONE,
                &["curtain", "curtain2", "a"],
                FIXED_TOP,
                52,
            ),
        ),
        (
            "s-overlay-71",
            program(
                &show("curtain", 0, 144),
                TOP_OVERLAY,
                &["curtain"],
                FIXED_OVERLAY,
                64,
            ),
        ),
        (
            "s-twoshow-59",
            program(
                &format!("{}{}", show("curtain", 8, 60), show("curtain2", 60, 144)),
                TOP_ONE,
                &["curtain", "curtain2"],
                FIXED_TOP,
                52,
            ),
        ),
        (
            "fixed-y-overlay-71",
            program(
                &format!("{}{fixed_y}", show("curtain", 0, 144)),
                TOP_OVERLAY,
                &["curtain", "a"],
                FIXED_OVERLAY,
                64,
            ),
        ),
        (
            "y-then-show-71",
            program(
                &format!("{}{}", scroll_y("a", 8, 72), show("curtain", 72, 144)),
                TOP_ONE,
                &["curtain", "a"],
                FIXED_TOP,
                64,
            ),
        ),
        (
            "show-then-y-59",
            program(
                &format!("{}{}", show("curtain", 8, 60), scroll_y("a", 60, 144)),
                TOP_ONE,
                &["curtain", "a"],
                FIXED_TOP,
                52,
            ),
        ),
        // The control with no show band: the toolchain built it before.
        (
            "control-y-overlay-71",
            program(
                &scroll_y("a", 0, 144),
                TOP_OVERLAY,
                &["a"],
                FIXED_OVERLAY,
                64,
            ),
        ),
        (
            "control-two-y-59",
            program(
                &format!("{}{}", scroll_y("a", 8, 60), scroll_y("a2", 60, 144)),
                TOP_ONE,
                &["a", "a2"],
                FIXED_TOP,
                52,
            ),
        ),
    ];
    let mut failed = Vec::new();
    for (name, src) in &cases {
        let name = format!("split-{name}");
        if let Some(bad) = every_frame_with(&name, src, 40, &ball_art())
            && !bad.is_empty()
        {
            failed.push(format!("{name}: {} problems, first: {}", bad.len(), bad[0]));
        }
    }
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}
