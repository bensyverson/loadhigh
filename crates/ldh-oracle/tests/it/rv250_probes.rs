//! Review rv250's probes of 2299ba69 (a saved text's say wraps at its
//! await) and 1fda918f (walks and hUGEDriver banked). Each needs gbcli and
//! fails without it.

use crate::rv114_probes::must_agree;
use crate::text_waits::{box_series, input};

fn need_gbcli() {
    assert!(
        crate::support::gbcli().is_some(),
        "rv250 probes need gbcli: set LDH_GBCLI"
    );
}

/// A program whose saved set holds text, saying a stored text that is a
/// the saved text itself, restored, of 128 glyphs: the most the buffer
/// holds, over four pages.
fn long_literal_source() -> String {
    let words = "ALPHA BRAVO CHARLIE DELTA ECHO FOXTROT GOLF HOTEL INDIA JULIET KILO LIMA MIKE NOVEMBER OSCAR PAPA QUEBEC ROMEO SIERRA TANGO UNIZ";
    assert_eq!(words.len(), 128);
    format!(
        r#"game Rv250Long {{ target: dmg, edition: 1, sram: 8192 }}
var name: text = "{words}" saved
var ok: bool = false
var step: u8 = 0
scene S {{
  messages rows 2 at row 14
  save(0)
  name = ""
  ok = restore(0)
  await say name
  step = 1
  loop {{ yield }}
}}
start S
"#
    )
}

fn long_presses() -> Vec<(u32, &'static [&'static str])> {
    (1..=10).map(|k| (k * 40, &["a"][..])).collect()
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv250_a_restored_128_glyph_text_pages_as_the_interpreter_does() {
    need_gbcli();
    let src = long_literal_source();
    must_agree("rv250-long", &src, &input(440, &long_presses()));
    let at: Vec<u32> = (0..10).map(|k| 30 + k * 40).collect();
    let d = box_series("rv250-longcells", &src, &long_presses(), &at, 14).expect("built");
    assert!(d.is_empty(), "{}", d.join("\n"));
}

/// A restored saved text as a dialog's text, then with a choice. (A menu
/// item that is a stored text is refused by name, question 921.)
const DIALOG_MENU: &str = r#"game Rv250Dm { target: dmg, edition: 1, sram: 8192 }
var name: text = "THE QUICK BROWN FOX JUMPS OVER THE LAZY DOG" saved
var ok: bool = false
var step: u8 = 0
var pick: u8 = 9
scene S {
  messages rows 2 at row 14
  save(0)
  name = ""
  ok = restore(0)
  await dialog name
  step = 1
  await dialog name choice ["YES", "NO"]
  step = 2
  loop { yield }
}
start S
"#;

fn dm_presses() -> Vec<(u32, &'static [&'static str])> {
    vec![
        (40, &["a"]),
        (80, &["a"]),
        (120, &["a"]),
        (160, &["right"]),
        (170, &["a"]),
    ]
}

#[test]
fn rv250_a_restored_text_in_a_dialog_agrees() {
    need_gbcli();
    must_agree("rv250-dm", DIALOG_MENU, &input(200, &dm_presses()));
    let d = box_series(
        "rv250-dmcells",
        DIALOG_MENU,
        &dm_presses(),
        &[30, 70, 110, 150, 165, 190],
        14,
    )
    .expect("built");
    assert!(d.is_empty(), "{}", d.join("\n"));
}

/// 1fda918f: a family's scripts that fit one bank alone, beside a walk
/// that does not, with ROM0 nearly empty. On the parent the walk was a
/// ROM0 section, so this placed; now the walk must join its scene's bank
/// and the plan refuses the game (D-ROM-OVERFLOW) with ~16 KB of ROM0
/// unused. Plan-level, no gbcli.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv250_a_walk_past_its_families_bank_falls_back_to_rom0_with_room() {
    use ldh_gb::{BANK_BYTES, Unit};
    let src = r"game Two { target: dmg, edition: 1 }
var i: u8 = 0
scene One {
  loop {
    i += 1
    if i == 4 { goto Two }
    yield
  }
}
scene Two {
  loop {
    i += 1
    yield
  }
}
start One
";
    let parses = vec![ldh_syntax::check("p.ldh", src)];
    let checked = ldh_check::check(&parses);
    let p = ldh_lower::lower(&checked).unwrap();
    let banked = ldh_gb::emit_measuring(&p).unwrap();
    let two = p.scripts.iter().position(|s| s.name == "Two.main").unwrap();
    let unit = |name: &str| {
        banked
            .units
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, u)| *u)
    };
    let mut map = String::from("SUMMARY:\n\nROMX bank #1:\n");
    for line in banked.asm.lines().filter(|l| l.starts_with("SECTION ")) {
        if line.contains("WRAM") || line.contains("HRAM") {
            continue;
        }
        let name = line.split('"').nth(1).unwrap();
        let bytes = match unit(name) {
            Some(Unit::Script(s)) if s == two => BANK_BYTES - 50,
            Some(Unit::Walk(1)) => 100,
            Some(_) => 10,
            None => 1,
        };
        map.push_str(&format!(
            "\tSECTION: $4000-$4000 (${bytes:04x} bytes) [\"{name}\"]\n"
        ));
    }
    let plan = ldh_gb::plan_banks(&p, &banked, &map);
    assert!(
        plan.is_ok(),
        "ROM0 has room for the 100-byte walk, yet: {:?}",
        plan.err()
    );
}
