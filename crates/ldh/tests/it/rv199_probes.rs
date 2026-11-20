//! Review rv199 of 0c480e61 (declared fixed fonts): programs that draw in
//! two declared fonts beside the game font, each hole kind, a literal
//! glyph equal to a hole's digit, a column known only when it runs, the
//! fixed layer, and a declared game font; `ldh test --on both` must agree
//! on every `shown` and every screen cell's tile.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::rv102_probes::gbcli;

/// Every character the probes draw, each with its own ink so no two
/// glyphs share a shape.
const CHARS: &str = " ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-.+";

fn yaff(name: &str, salt: u8) -> String {
    let mut s = format!("name: {name}\n");
    for (i, c) in CHARS.chars().enumerate() {
        let key = if c == ' ' {
            "u+0020".to_owned()
        } else {
            format!("'{c}'")
        };
        s.push_str(&format!("\n{key}:\n"));
        let row = if c == ' ' {
            0
        } else {
            (i as u8).wrapping_mul(37) ^ salt | 1
        };
        let line: String = (0..8)
            .map(|b| if row & (0x80 >> b) != 0 { '@' } else { '.' })
            .collect();
        for _ in 0..8 {
            s.push_str(&format!("    {line}\n"));
        }
    }
    s
}

fn game_of(name: &str, source: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("rv199-fonts")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("assets/fonts")).unwrap();
    std::fs::create_dir_all(dir.join(".gbcli")).unwrap();
    std::fs::write(dir.join("assets/fonts/talk.yaff"), yaff("talk", 0x5A)).unwrap();
    std::fs::write(dir.join("assets/fonts/big.yaff"), yaff("big", 0xC3)).unwrap();
    std::fs::write(dir.join("f.ldh"), source).unwrap();
    dir
}

fn passes_on_both(name: &str, source: &str) {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = game_of(name, source);
    let o = Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args(["test", "f.ldh", "--on", "both", "--json"])
        .current_dir(&dir)
        .env("LDH_GBCLI", &bin)
        .output()
        .unwrap();
    let out = format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    );
    assert_eq!(o.status.code(), Some(0), "{out}");
    let v: serde_json::Value =
        serde_json::from_str(out.trim()).unwrap_or_else(|e| panic!("{e}: {out}"));
    for t in v["result"]["tests"].as_array().unwrap() {
        assert_eq!(t["status"], "pass", "{v}");
        assert_eq!(t["rom"]["status"], "pass", "{v}");
    }
}

const HEAD: &str = "game F { target: dmg, edition: 1 }
font talk fixed from \"assets/fonts/talk.yaff\"
font big fixed from \"assets/fonts/big.yaff\"
enum Mood { Calm, Mad }
var n: u8 = 7
var w: u16 = 42
var s: i8 = -3
var x: fx = 1.5
var b: bool = true
var m: Mood = .Mad
var c: u8 = 3
";

/// Each hole kind in two declared fonts beside the game font's, and a
/// literal 7 beside a hole's 7 in a font.
#[test]
fn rv199_every_hole_kind_in_two_declared_fonts_agrees_on_both() {
    passes_on_both(
        "holes",
        &format!(
            "{HEAD}scene S {{
  text \"A{{n}}\" at (0, 0) on bg
  text \"B{{n}}{{w:5}}\" at (0, 1) on bg font talk
  text \"C{{s}}{{x:.2}}\" at (0, 2) on bg font big
  text \"D{{b}}{{m}}\" at (0, 3) on bg font talk
  text \"7{{n}}7\" at (0, 4) on bg font big
  text \"E{{w:+}}{{n:03}}\" at (0, 5) on bg font big
  text \"F{{x}}\" at (0, 6) on bg
  loop {{ yield }}
}}
start S
test Holes \"every hole kind\" {{
  tick 3
  expect shown(\"A7\")
  expect shown(\"B7   42\")
  expect shown(\"C-31.50\")
  expect shown(\"DtrueMad\")
  expect shown(\"777\")
  expect shown(\"E+42007\")
  screen \"holes.png\"
}}
"
        ),
    );
}

/// A column known only when the text runs (textplace.asm), and the same
/// text redrawn after its hole changes. Red: the first text's remap
/// loses DE (see the next probe).
#[test]
fn rv199_a_declared_font_text_placed_at_run_time_agrees_on_both() {
    passes_on_both(
        "placed",
        &format!(
            "{HEAD}scene S {{
  text \"E{{n}}\" at (c, 5) on bg font talk
  yield
  n = 19
  c = 6
  text \"G{{n}}{{s}}\" at (c, 7) on bg font big
  loop {{ yield }}
}}
start S
test Placed \"placed at run time\" {{
  tick 4
  expect shown(\"E7\")
  expect shown(\"G19-3\")
  screen \"placed.png\"
}}
"
        ),
    );
}

/// The smallest case: a text with a hole in a declared font, then a yield
/// and a store. ldh-gb text.rs emits `ld de, FontRemapN` / `call
/// TextRemap` with no save of DE, which queue.asm's text routines keep
/// ("DE is kept throughout": the owner's base), so the script's resume is
/// lost and `c = 6` never runs on the ROM.
#[test]
fn rv199_a_text_with_a_hole_in_a_declared_font_keeps_the_scripts_base() {
    passes_on_both(
        "base",
        "game F { target: dmg, edition: 1 }
font talk fixed from \"assets/fonts/talk.yaff\"
var n: u8 = 7
var c: u8 = 3
scene S {
  text \"E{n}\" at (3, 5) on bg font talk
  yield
  c = 6
  loop { yield }
}
start S
test Base \"the script goes on after the text\" {
  tick 3
  expect c == 6
}
",
    );
}

/// The fixed layer (a hud), in a declared font with a hole.
#[test]
fn rv199_a_declared_font_text_on_the_fixed_layer_agrees_on_both() {
    passes_on_both(
        "fixed",
        &format!(
            "{HEAD}scene S {{
  hud bottom 1
  text \"H{{n}}\" at (0, 17) font talk
  text \"I{{w}}\" at (0, 0) on bg font big
  loop {{ yield }}
}}
start S
test Fixed \"on the fixed layer\" {{
  tick 3
  expect shown(\"H7\")
  expect shown(\"I42\")
  screen \"fixed.png\"
}}
"
        ),
    );
}

/// A declared game font, and a text in another declared font, with holes.
#[test]
fn rv199_a_declared_game_font_beside_another_agrees_on_both() {
    passes_on_both(
        "gamefont",
        "game F { target: dmg, edition: 1, font: talk }
font talk fixed from \"assets/fonts/talk.yaff\"
font big fixed from \"assets/fonts/big.yaff\"
var n: u8 = 7
scene S {
  text \"A{n}\" at (0, 0) on bg
  text \"B{n}\" at (0, 1) on bg font talk
  text \"C{n}\" at (0, 2) on bg font big
  loop { yield }
}
start S
test Game \"a declared game font\" {
  tick 3
  expect shown(\"A7\")
  expect shown(\"B7\")
  expect shown(\"C7\")
  screen \"game.png\"
}
",
    );
}
