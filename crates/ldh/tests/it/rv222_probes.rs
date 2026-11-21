//! Review rv222's probes of commit 86ff93d2 (leaf 0w3hq4): the stored-text
//! shapes in a declared font the commit's own tests do not reach — a
//! stored text with a parked tail beside its remap, a say that wraps at
//! run time in a declared font, and a stored text shown in two declared
//! fonts (each font then holds every glyph the program's stored texts can
//! show, glyphs.rs ▸ `stored_glyphs`). Each runs `ldh test --on both`, so
//! the interpreter and the ROM must agree on `shown` and on the screen.

use crate::test_on_rom_fonts::{game_of, passes_on_both, passes_on_both_in, yaff};

/// A stored text beside a trailing literal, drawn in a declared font:
/// the pieces end in the remap, which must run after the parked tail
/// (ldh-gb text.rs ▸ `pieces_at`), so the tail's glyphs are remapped too.
/// The same template is said in a box in the font, whose DynSay buffer
/// takes the same path.
#[test]
fn a_stored_text_with_a_parked_tail_in_a_declared_font_agrees_on_both() {
    passes_on_both(
        "rv222-parked",
        "game F { target: dmg, edition: 1 }
font talk fixed from \"assets/fonts/talk.yaff\"
var u: text = \"H\"
scene S {
  messages rows 2 at row 16 font talk
  text \"{u}I\" at (0, 0) on bg font talk
  await say \"{u}I\" speed max
  loop { yield }
}
start S
test Parked \"a stored text with a tail in a declared font\" {
  tick 3
  expect shown(\"HI\")
  screen \"parked.png\"
}
",
    );
}

/// A say of a stored text that wraps at run time (the program stores a
/// template with holes, so no compile-time wrap knows what it shows):
/// its formatted buffer holds the declared font's numbers after the
/// remap, and the ROM's line breaker must class them as the interpreter
/// classes their characters (textwait.asm ▸ GlyphClass, built over every
/// font's glyphs).
#[test]
fn a_stored_say_that_wraps_at_run_time_in_a_declared_font_agrees_on_both() {
    passes_on_both(
        "rv222-wrap",
        "game F { target: dmg, edition: 1 }
font talk fixed from \"assets/fonts/talk.yaff\"
var n: u8 = 3
var holey: text = \"N{n}\"
var t: text = \"GO\"
scene S {
  messages rows 2 at row 16 font talk
  t = \"II II II II HH HH HH\"
  await say t speed max
  loop { yield }
}
start S
test Wrap \"a stored say wrapping at run time in a declared font\" {
  tick 4
  expect shown(\"II II II II HH\")
  screen \"wrap.png\"
}
",
    );
}

/// A stored text shown in two declared fonts: both hold every glyph the
/// program's stored texts can show and remap into their own numbers, and
/// the program still fits ROM0 with both fonts linked.
#[test]
fn a_stored_text_in_two_declared_fonts_agrees_on_both() {
    const TWO_FONTS: &str = "game F { target: dmg, edition: 1 }
font talk fixed from \"assets/fonts/talk.yaff\"
font big fixed from \"assets/fonts/big.yaff\"
var t: text = \"HI\"
scene S {
  messages rows 2 at row 16 font talk
  text t at (0, 0) on bg font talk
  text t at (0, 1) on bg font big
  await say t speed max
  loop { yield }
}
start S
test TwoFonts \"a stored text in two declared fonts\" {
  tick 3
  expect shown(\"HI\")
  screen \"twofonts.png\"
}
";
    let dir = game_of("rv222-twofonts", TWO_FONTS);
    // big's art: talk's glyphs, the name apart, so the two runs differ.
    let mut big = yaff();
    big = big.replacen("name: talk", "name: big", 1);
    std::fs::write(dir.join("assets/fonts/big.yaff"), big).unwrap();
    passes_on_both_in(&dir);
}
