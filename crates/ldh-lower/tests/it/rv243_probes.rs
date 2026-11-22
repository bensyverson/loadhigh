//! Review rv243's probes of commits 88c66d1e and 48770a9b
//! (`ldh_ir::sav::save_glyphs`, the hosts' list a restore maps a saved
//! text's codes back through) and 75628301 (a computed picture's blit).
//! The save table is the lowered game font's run; a glyph it numbers and
//! the walk misses is one the ROM restores and every host restores as the
//! blank.

use ldh_ir::ast::Glyph;
use ldh_ir::sav;

fn lists(name: &str, text: &str) -> (Vec<char>, Vec<Glyph>) {
    let parses = vec![ldh_syntax::check(&format!("{name}.ldh"), text)];
    let checked = ldh_check::check(&parses);
    assert!(
        checked.runnable().is_some(),
        "{name} does not check: {:?} {:?}",
        parses[0]
            .errors()
            .iter()
            .map(|d| d.message.clone())
            .collect::<Vec<_>>(),
        checked
            .diagnostics
            .iter()
            .map(|d| (d.code.name(), d.message.clone()))
            .collect::<Vec<_>>()
    );
    let lir = ldh_lower::lower(&checked).unwrap_or_else(|e| panic!("{name}: {e}"));
    (
        sav::game_glyphs(&lir.font, &lir.fonts).to_vec(),
        sav::save_glyphs(&checked.typed),
    )
}

/// The table's glyphs no host hands.
fn missing(name: &str, text: &str) -> Vec<char> {
    let (table, host) = lists(name, text);
    table
        .into_iter()
        .filter(|c| !host.contains(&Glyph::Char(*c)))
        .collect()
}

/// An enum hole in a saved text shows the member's name, whose letters the
/// lowering numbers (`DescPiece::Name`'s literals, glyphs.rs ▸ `number`)
/// and no literal of the program spells; the walk adds only
/// `HOLE_GLYPHS` for a hole.
const ENUM_HOLE: &str = r#"game Rv243Enum { target: dmg, edition: 1, sram: 8192 }
enum Mood { calm, wild }
var m: Mood = .wild
var t: text = "{m}" saved
scene S {
  clear(bg)
  text t at (0, 0)
  save(0)
  wait 1
}
start S
"#;

/// rv243 F1: the ROM's table numbers the enum member names' letters, which
/// no host hands, so the interpreter restores `"wild"` as four blanks
/// while the ROM restores `"wild"`.
#[test]
#[ignore = "red probe: rv243 F1 (an enum, dir, row or bool hole's name glyphs are numbered and no host hands them)"]
fn an_enum_holes_name_glyphs_are_hosts_glyphs() {
    let m = missing("rv243-enum", ENUM_HOLE);
    assert!(
        m.is_empty(),
        "the save table numbers {m:?}, which no host hands"
    );
}

/// The finding's polarity, green while it stands: the table numbers the
/// names' letters and the hosts hand none of them.
#[test]
fn an_enum_holes_name_glyphs_are_numbered_and_no_host_hands_them() {
    let m = missing("rv243-enum", ENUM_HOLE);
    for c in ['w', 'i', 'l', 'd', 'c', 'a'] {
        assert!(m.contains(&c), "{c:?} should be missing today: {m:?}");
    }
}

/// The same for a `bool` hole (`"true"`/`"false"`), the other name kind
/// the save encoder spells (ldh-interp text_format.rs ▸ `scalar`).
#[test]
#[ignore = "red probe: rv243 F1 (an enum, dir, row or bool hole's name glyphs are numbered and no host hands them)"]
fn a_bool_holes_glyphs_are_hosts_glyphs() {
    const BOOL_HOLE: &str = r#"game Rv243Bool { target: dmg, edition: 1, sram: 8192 }
var lit: bool = true
var t: text = "{lit}" saved
scene S {
  clear(bg)
  text t at (0, 0)
  save(0)
  wait 1
}
start S
"#;
    let m = missing("rv243-bool", BOOL_HOLE);
    assert!(
        m.is_empty(),
        "the save table numbers {m:?}, which no host hands"
    );
}

/// SUSPECTED (rv243 S1), the reverse direction: the walk hands every
/// `HOLE_GLYPHS` glyph for any hole, while a build with only a `u8` hole
/// numbers the digits alone, so the hosts' list holds `-`, `.` and `+`,
/// which the table lacks. A record from another build holding `-` then
/// restores as `-` on an interpreter handed this list and as the blank on
/// the ROM. No host carries a `.sav` across builds today (`ldh run` and
/// `ldh test` start with no battery), so only `RunOptions` reaches it.
/// Green: it pins the asymmetry, not a defect.
#[test]
fn the_hosts_list_holds_hole_signs_a_u8_only_build_does_not_number() {
    const U8_HOLE: &str = r#"game Rv243U8 { target: dmg, edition: 1, sram: 8192 }
var n: u8 = 3
var t: text = "{n}" saved
scene S {
  clear(bg)
  text t at (0, 0)
  save(0)
  wait 1
}
start S
"#;
    let (table, host) = lists("rv243-u8", U8_HOLE);
    for c in ['-', '.', '+'] {
        assert!(!table.contains(&c), "the table lacks {c:?}: {table:?}");
        assert!(host.contains(&Glyph::Char(c)), "the hosts hand {c:?}");
    }
}
