//! Leaf jhPZgQ (1): a stored template's hole that is an element of a base
//! at an index (04 Revision 1130): a top-level `let` array's, a
//! table's or a `var` array's element, at an index read when shown or
//! copied when stored, as the interpreter's text_store.rs ▸ find_source
//! keeps it. The Japanese reference game's language setting picks its
//! texts this way (rulings ▸ Hundred-twenty-second round 1). Names carry
//! the `el71-` prefix: must_agree's work folder is shared by name.

use crate::rv114_probes::{must_agree, ticks};
use crate::text_cells::cell_differences;

/// Every base and index the piece takes: a `let` array of texts and of
/// `u8`s, a table's cell, a `var` array of `u16`s and of records (a name
/// and an `fx`), each at a `var` index read when shown; at a local index
/// copied when stored; a row value's cell; a constant index; and a start
/// value's holes.
const HOLES: &str = r#"game El71Holes { target: dmg, edition: 1 }
let HELLO: text[2] = ["HELLO", "KONNICHIWA"]
let NUMS: u8[3] = [7, 8, 9]
record Line { en: text, jp: text }
table lines: Line (en, jp) {
  GOOD: "GOOD DAY" "KONNICHIWA"
  YES: "YES" "HAI"
}
enum Mood { calm, angry }
record Who { mood: Mood, hp: fx }
var lang: u8 = 0
var counts: u16[3] = [100, 200, 300]
var whos: Who[2] = [Who(mood: .calm, hp: 1.5), Who(mood: .angry, hp: -2.25)]
var r: lines.Row = lines.YES
var first: text = "S {HELLO[lang]} {lines[lang].en}"
var shown: text
var other: text
var third: text
scene S {
  shown = "A {HELLO[lang]} B {NUMS[lang]}"
  other = "{lines[lang].jp}/{counts[lang]:5}/{whos[lang].mood} {whos[lang].hp}"
  let k: u8 = 1
  third = "{HELLO[k]} {counts[k]} {lines[k].en} {r.jp} {HELLO[0]}"
  every frame {
    text first at (0, 0)
    text shown at (0, 2)
    text other at (0, 4)
    text third at (0, 6)
    lang = (lang + 1) % 2
    counts[1] = counts[1] + 1
    r = lines.GOOD
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_stored_hole_at_an_index_shows_on_the_rom_as_on_the_interpreter() {
    must_agree("el71-holes", HOLES, &ticks(5));
    for n in [2, 3, 4] {
        if let Some(d) = cell_differences("el71-holecells", HOLES, n) {
            assert!(d.is_empty(), "after {n} ticks:\n{}", d.join("\n"));
        }
    }
}

/// What the piece does not take stays refused by name: a local array's
/// element at an index read when shown (the interpreter copies the whole
/// local, question 602 (b)), while the same element at a constant index,
/// taken when stored, builds.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_local_arrays_element_at_a_live_index_is_refused_by_name() {
    let src = |hole: &str| {
        format!(
            r#"game El71Local {{ target: dmg, edition: 1 }}
var lang: u8 = 0
var kept: text
scene S {{
  let loc: u8[2] = [4, 5]
  let k: u8 = 1
  kept = "{{{hole}}}"
  text kept at (0, 0)
}}
start S
"#
        )
    };
    let lower = |src: &str| {
        let parses = vec![ldh_syntax::check("el71-local.ldh", src)];
        let checked = ldh_check::check(&parses);
        assert!(
            checked
                .diagnostics
                .iter()
                .all(|d| d.severity != ldh_diag::Severity::Error),
            "{:?}",
            checked.diagnostics
        );
        ldh_lower::lower(&checked).map(|_| ())
    };
    let refused = lower(&src("loc[lang]")).expect_err("refused");
    assert!(
        refused.to_string().contains("question 602 (b)"),
        "{refused}"
    );
    lower(&src("loc[1]")).expect("a local's element at a constant index builds");
}

/// A stored text's element hole reads its table from whatever bank is
/// switched in, so a banked game keeps that table in ROM0, as it does one
/// read through the cursor; it builds banked and agrees.
#[test]
fn a_banked_game_keeps_an_element_holes_table_in_rom0() {
    let lir = crate::banks_rom::lowered("el71-banked", HOLES, true);
    assert!(!lir.tables.is_empty(), "the holes read a table");
    // A table the plan may move is a unit; one kept in ROM0 is none.
    let banked = ldh_gb::emit_measuring(&lir).expect("measuring assembly");
    for (name, unit) in &banked.units {
        assert!(
            !matches!(unit, ldh_gb::Unit::Table(_)),
            "{name} may leave ROM0"
        );
    }
    crate::text66_tables::banked_agrees("el71-banked", HOLES, 5);
}

/// txt68's first question: a program whose holes are integers only, of
/// formats TextU8 and TextU16 do not take, shows them through textfixed.asm
/// but never a fixed-point value's shortest decimal, so it keeps no
/// 256-byte `FixShortest` table in ROM0; one with a bare `fx` hole does.
/// (text_ints.rs builds such integer-only programs and agrees.)
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_an_integer_only_program_keeps_no_fixshortest_table() {
    let asm = |hole: &str| {
        let src = format!(
            "game El71Fix {{ target: dmg, edition: 1 }}\nvar n: i16 = -5\nvar x: fx = 1.5\n\
             scene S {{\n  every frame {{\n    text \"{hole}\" at (0, 0)\n  }}\n}}\nstart S\n"
        );
        let lir = crate::banks_rom::lowered("el71-fix", &src, true);
        ldh_gb::emit(&lir).expect("emits")
    };
    assert!(!asm("{n:+}").contains("FixShortest:"), "an integer's hole");
    assert!(asm("{x}").contains("FixShortest:"), "a bare fx hole");
}
