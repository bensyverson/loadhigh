//! Leaf zjIUwe: a declared fixed font on both executors. A program draws a
//! `text` in the built-in game font beside one in `talk`, a declared fixed
//! font (with a hole, whose digits the ROM remaps into talk's numbers),
//! and types a `say` in a box declared in talk; `ldh test --on both`
//! agrees on what `shown` reads and on every screen cell's tile, and the
//! built ROM holds talk's converted glyphs at their glyph numbers.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::rv102_probes::gbcli;

/// Each glyph of `talk` and the byte every one of its 8 rows holds.
const GLYPHS: [(&str, u8); 14] = [
    ("u+0020", 0x00),
    ("'H'", 0xC3),
    ("'I'", 0x18),
    ("'\u{25BC}'", 0xFF),
    ("'0'", 0x81),
    ("'1'", 0x81),
    ("'2'", 0x81),
    ("'3'", 0x81),
    ("'4'", 0x81),
    ("'5'", 0x81),
    ("'6'", 0x81),
    ("'7'", 0x7E),
    ("'8'", 0x81),
    ("'9'", 0x81),
];

/// The talk font's art from `GLYPHS`; shared with review rv222's probes.
pub(crate) fn yaff() -> String {
    let mut s = String::from("name: talk\n");
    for (key, row) in GLYPHS {
        s.push_str(&format!("\n{key}:\n"));
        let line: String = (0..8)
            .map(|b| if row & (0x80 >> b) != 0 { '@' } else { '.' })
            .collect();
        for _ in 0..8 {
            s.push_str(&format!("    {line}\n"));
        }
    }
    s
}

/// The numbering (09 ▸ Subsetting and numbering, Revision 1040): the game
/// font's H 1 and I 2, then the hole's digits by code point, 3 to 12;
/// talk's space (20 in the box's blanking) 13, H 14, I 15, ▼ 16, then its
/// hole's digits, 17 to 26, so talk's 7 is 24.
const SOURCE: &str = "game F { target: dmg, edition: 1 }
font talk fixed from \"assets/fonts/talk.yaff\"
var n: u8 = 7
scene S {
  messages rows 2 at row 16 font talk
  text \"HI\" at (0, 0) on bg
  text \"IH{n}\" at (0, 2) on bg font talk
  await say \"HI\" speed max
  loop { yield }
}
start S
test Fonts \"text and a say in a declared font\" {
  tick 3
  expect shown(\"HI\")
  expect shown(\"IH7\")
  expect shown(\"\u{25BC}\")
  screen \"fonts.png\"
}
";

/// The game in its own folder `name`, each test's apart (the suite runs
/// them in parallel), with its own gbcli session store.
fn game(name: &str) -> PathBuf {
    game_of(name, SOURCE)
}

pub(crate) fn game_of(name: &str, source: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("test-on-rom-fonts")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("assets/fonts")).unwrap();
    std::fs::create_dir_all(dir.join(".gbcli")).unwrap();
    std::fs::write(dir.join("assets/fonts/talk.yaff"), yaff()).unwrap();
    std::fs::write(dir.join("f.ldh"), source).unwrap();
    dir
}

fn ldh(bin: &Path, dir: &Path, args: &[&str]) -> (Option<i32>, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args(args)
        .current_dir(dir)
        .env("LDH_GBCLI", bin)
        .output()
        .unwrap();
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    );
    (o.status.code(), text)
}

#[test]
fn text_and_a_say_in_a_declared_font_agree_on_both() {
    passes_on_both("both", SOURCE);
}

/// A say whose text has a hole is formatted and wrapped on the ROM at its
/// `await` (ldh-lower dyn_says.rs): its buffer is remapped into the box's
/// font as a `text`'s is.
#[test]
fn a_say_with_a_hole_in_a_declared_font_agrees_on_both() {
    passes_on_both(
        "dyn",
        "game F { target: dmg, edition: 1 }
font talk fixed from \"assets/fonts/talk.yaff\"
var n: u8 = 7
scene S {
  messages rows 2 at row 16 font talk
  await say \"HI {n} HI\" speed max
  loop { yield }
}
start S
test Dyn \"a say with a hole in a declared font\" {
  tick 3
  expect shown(\"HI 7 HI\")
  screen \"dyn.png\"
}
",
    );
}

/// A dialog's choice draws in the box's font, its cursor's moves too, as
/// the interpreter's say.rs draws it (`▶` is not in talk: both draw its
/// number blank).
#[test]
fn a_dialog_in_a_declared_font_agrees_on_both() {
    passes_on_both(
        "dialog",
        "game F { target: dmg, edition: 1 }
font talk fixed from \"assets/fonts/talk.yaff\"
var picked: u8 = 9
scene S {
  messages rows 2 at row 16 font talk
  let c = await dialog \"HI\" choice [\"HI\", \"IH\"]
  match c {
    .Pick(i) => { picked = i }
    .Back => { picked = 50 }
  }
  loop { yield }
}
start S
test Dialog \"a dialog in a declared font\" {
  tick 1
  press a
  expect shown(\"\u{25B6}HI  IH\")
  press right
  tick 1
  expect shown(\" HI \u{25B6}IH\")
  screen \"dialog.png\"
  press a
  expect picked == 1
}
",
    );
}

/// Leaf 0w3hq4: stored texts in a declared font. A `text` place holding a
/// literal and then a template with a hole, drawn in talk, and a say of
/// it in a box in talk (wrapped at the `await`, since the program stores
/// a template with holes): the ROM's stored glyphs are the game font's
/// numbers, remapped into talk's, so every cell's tile agrees.
#[test]
fn a_stored_text_in_a_declared_font_agrees_on_both() {
    passes_on_both(
        "stored",
        "game F { target: dmg, edition: 1 }
font talk fixed from \"assets/fonts/talk.yaff\"
var n: u8 = 7
var t: text = \"HI\"
scene S {
  messages rows 2 at row 16 font talk
  text t at (0, 0) on bg font talk
  t = \"IH{n}\"
  n = 3
  text t at (0, 2) on bg font talk
  await say t speed max
  loop { yield }
}
start S
test Stored \"a stored text in a declared font\" {
  tick 3
  expect shown(\"HI\")
  expect shown(\"IH3\")
  screen \"stored.png\"
}
",
    );
}

/// A say of a stored text laid out at compile time for each descriptor
/// (the program stores no template with holes): its pages in talk.
#[test]
fn a_say_of_a_stored_literal_in_a_declared_font_agrees_on_both() {
    passes_on_both(
        "stored-say",
        "game F { target: dmg, edition: 1 }
font talk fixed from \"assets/fonts/talk.yaff\"
var t: text = \"HI\"
scene S {
  messages rows 2 at row 16 font talk
  t = \"IHI\"
  await say t speed max
  loop { yield }
}
start S
test StoredSay \"a say of a stored literal in a declared font\" {
  tick 3
  expect shown(\"IHI\")
  screen \"stored-say.png\"
}
",
    );
}

/// `source`'s one test passes on both executors.
pub(crate) fn passes_on_both(name: &str, source: &str) {
    passes_on_both_in(&game_of(name, source));
}

/// [`passes_on_both`] in the folder `game_of` already made, so a probe can
/// add more art (review rv222: a second font) before the run.
pub(crate) fn passes_on_both_in(dir: &Path) {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let (code, out) = ldh(&bin, dir, &["test", "f.ldh", "--on", "both", "--json"]);
    assert_eq!(code, Some(0), "{out}");
    let v: serde_json::Value =
        serde_json::from_str(out.trim()).unwrap_or_else(|e| panic!("{e}: {out}"));
    let t = &v["result"]["tests"][0];
    assert_eq!(t["status"], "pass", "{v}");
    assert_eq!(t["rom"]["status"], "pass", "{v}");
}

/// The ROM loads talk's glyphs at their numbers with the display off, and
/// ldh-std's glyphs for the built-in game font.
#[test]
fn the_rom_holds_a_declared_fonts_glyphs_at_their_numbers() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = game("vram");
    let (code, out) = ldh(&bin, &dir, &["build", "f.ldh", "--out", "f.gb"]);
    assert_eq!(code, Some(0), "{out}");
    let tile = |n: u8| format!("[${:04X}]", ldh_ir::lir::background_address(n));
    let reads = [tile(1), tile(14), tile(15), tile(16), tile(24)];
    let mut args: Vec<&str> = vec!["run", "f.gb", "--session", "fonts", "--frames", "30"];
    for r in &reads {
        args.extend(["--read", r.as_str()]);
    }
    args.push("--json");
    let o = Command::new(&bin)
        .args(&args)
        .current_dir(&dir)
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&o.stdout);
    assert_eq!(
        o.status.code(),
        Some(0),
        "{text}{}",
        String::from_utf8_lossy(&o.stderr)
    );
    let v: serde_json::Value =
        serde_json::from_str(text.trim()).unwrap_or_else(|e| panic!("{e}: {text}"));
    let got: Vec<i64> = v["result"]["reads"]
        .as_array()
        .unwrap_or_else(|| panic!("{v}"))
        .iter()
        .map(|r| r["value"].as_i64().unwrap_or(-1))
        .collect();
    // The built-in game font's H (its top row, 0x88); talk's H, I, ▼, 7.
    assert_eq!(got, vec![0x88, 0xC3, 0x18, 0xFF, 0x7E], "{v}");
}
