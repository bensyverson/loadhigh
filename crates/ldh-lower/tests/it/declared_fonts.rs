//! Leaf zjIUwe: text in a declared fixed font on the ROM (04 §7 ▸ Fonts in
//! text; 09 ▸ Fonts, Subsetting and numbering). The game font's glyphs
//! keep their numbers, from 1; each declared font's used glyphs follow
//! them, numbered by the same rule among themselves, so every glyph on
//! the screen is its own tile, glyph n at tile n. The digits a hole in a
//! declared font shows count 0 in that font, after its literals' glyphs
//! (09 Revision 1040). The ROM's hole routines write the game font's
//! digits, so a text in a declared font with holes ends in a
//! [`TextPiece::Remap`] into its font's numbers. Each declared font's
//! tiles are its converted glyphs (the art a host hands the lowering).

use ldh_ir::lir::{self, FontArt, FontArtGlyph, Op, TextPiece, TextWaitRun};
use ldh_lower::LowerError;

use crate::support::lower_text;

const HEAD: &str = "game P { target: dmg, edition: 1 }
font talk fixed from \"assets/fonts/talk.yaff\"
var n: u8 = 7
";

fn lowered(body: &str) -> lir::Program {
    lower_text("f", &format!("{HEAD}{body}")).unwrap_or_else(|e| panic!("{e}"))
}

fn refused(body: &str, why: &str) {
    match lower_text("f", &format!("{HEAD}{body}")) {
        Err(LowerError::Unsupported { what, .. }) => assert!(what.contains(why), "{what}"),
        other => panic!("not refused for {why}: {other:?}"),
    }
}

/// Every `Text` op's pieces, in script and block order.
fn texts(p: &lir::Program) -> Vec<Vec<TextPiece>> {
    p.scripts
        .iter()
        .flat_map(|s| &s.blocks)
        .flat_map(|b| &b.ops)
        .filter_map(|op| match op {
            Op::Text { pieces, .. } => Some(pieces.clone()),
            _ => None,
        })
        .collect()
}

/// Literal `i`'s glyphs, by number.
fn glyphs(p: &lir::Program, i: usize) -> Vec<u8> {
    p.texts[i].clone()
}

fn lit(pieces: &[TextPiece]) -> usize {
    match pieces[0] {
        TextPiece::Lit(i) => i,
        ref other => panic!("{other:?}"),
    }
}

const SIDE_BY_SIDE: &str = "scene S {
  text \"HI\" at (0, 0)
  text \"IH!\" at (0, 1) font talk
  loop { yield }
}
start S
";

#[test]
fn a_declared_fonts_glyphs_follow_the_game_fonts() {
    let p = lowered(SIDE_BY_SIDE);
    // The game font's H and I (a tie, by code point), then talk's three.
    assert_eq!(p.font, vec!['H', 'I', '!', 'H', 'I']);
    assert_eq!(p.fonts.len(), 2, "{:?}", p.fonts);
    assert_eq!(p.fonts[0].font, None, "the built-in game font's run");
    assert_eq!((p.fonts[0].first, p.fonts[0].len), (1, 2));
    assert_eq!(p.fonts[1].font.as_deref(), Some("talk"));
    assert_eq!((p.fonts[1].first, p.fonts[1].len), (3, 3));
    let t = texts(&p);
    assert_eq!(glyphs(&p, lit(&t[0])), vec![1, 2]);
    assert_eq!(glyphs(&p, lit(&t[1])), vec![5, 4, 3]);
}

/// A program with no declared font numbers as it always did, in one run
/// of the built-in game font, whose tiles are ldh-std's glyphs.
#[test]
fn a_program_without_a_declared_font_has_one_run_in_the_built_in_font() {
    let p = lower_text(
        "f",
        "game P { target: dmg, edition: 1 }\nscene S {\n  text \"HI\" at (0, 0)\n  loop { yield }\n}\nstart S\n",
    )
    .unwrap();
    assert_eq!(p.font, vec!['H', 'I']);
    assert_eq!(p.fonts.len(), 1, "{:?}", p.fonts);
    assert_eq!(p.fonts[0].font, None);
    assert_eq!((p.fonts[0].first, p.fonts[0].len), (1, 2));
    assert_eq!(p.fonts[0].tiles, built_in_tiles("HI"));
}

/// A program that draws no text has no run to load.
#[test]
fn a_program_that_draws_no_text_has_no_font_runs() {
    let p = lower_text(
        "f",
        "game P { target: dmg, edition: 1 }\nscene S {\n  loop { yield }\n}\nstart S\n",
    )
    .unwrap();
    assert!(p.fonts.is_empty(), "{:?}", p.fonts);
}

/// ldh-std's tiles for `chars`, 16 bytes a glyph, ink in both planes.
fn built_in_tiles(chars: &str) -> Vec<u8> {
    chars
        .chars()
        .flat_map(|c| {
            ldh_std::font::rows(c)
                .unwrap()
                .into_iter()
                .flat_map(|r| [r, r])
        })
        .collect()
}

/// A glyph the built-in font lacks is not loaded when it is last in the
/// run, and one before a glyph it has is loaded blank, so every number
/// that draws holds its tile.
#[test]
fn the_built_in_fonts_missing_glyphs_load_only_before_one_it_has() {
    let program = |text: &str| {
        lower_text(
            "f",
            &format!(
                "game P {{ target: dmg, edition: 1 }}\nscene S {{\n  text \"{text}\" at (0, 0)\n  loop {{ yield }}\n}}\nstart S\n"
            ),
        )
        .unwrap()
    };
    // Most used first, ties by code point: A twice, then B and \u{e9}.
    let last = program("AAB\\u{e9}");
    assert_eq!(last.font, vec!['A', 'B', '\u{e9}']);
    assert_eq!(last.fonts[0].tiles, built_in_tiles("AB"), "the é is last");
    let first = program("\\u{e9}\\u{e9}AB");
    assert_eq!(first.font, vec!['\u{e9}', 'A', 'B']);
    let blank = [0u8; 16];
    assert_eq!(
        first.fonts[0].tiles,
        [blank.to_vec(), built_in_tiles("AB")].concat(),
        "the é before A and B is loaded blank"
    );
}

/// `text … font NAME` naming the game font is the game font's text.
#[test]
fn a_text_naming_the_game_font_is_numbered_in_it() {
    let p = lower_text(
        "f",
        "game P { target: dmg, edition: 1, font: talk }
font talk fixed from \"assets/fonts/talk.yaff\"
scene S {
  text \"HI\" at (0, 0) font talk
  text \"IH\" at (0, 1)
  loop { yield }
}
start S
",
    )
    .unwrap();
    assert_eq!(p.font, vec!['H', 'I']);
    assert_eq!(p.fonts.len(), 1);
    assert_eq!(
        p.fonts[0].font.as_deref(),
        Some("talk"),
        "a declared game font"
    );
}

/// 09 Revision 1040: a hole's digits count 0 in the declared font, after
/// its literals' glyphs, by code point; the game font holds them too, as
/// the hole routines' output the remap reads.
#[test]
fn a_hole_in_a_declared_font_takes_its_digits_and_a_remap() {
    let p = lowered(
        "scene S {
  text \"N{n}\" at (0, 1) font talk
  loop { yield }
}
start S
",
    );
    let game: Vec<char> = ('0'..='9').collect();
    let talk: Vec<char> = std::iter::once('N').chain('0'..='9').collect();
    assert_eq!(p.font, [game.clone(), talk].concat());
    let t = texts(&p);
    assert!(matches!(t[0][1], TextPiece::U8(_)), "{:?}", t[0]);
    assert_eq!(
        t[0].last(),
        Some(&TextPiece::Remap { run: 1 }),
        "{:?}",
        t[0]
    );
    // Each game digit's number to talk's: '0' is 1 in the game font and
    // 12 in talk (after the game's ten digits and talk's N).
    let pairs: Vec<(u8, u8)> = (0..10).map(|d| (1 + d, 12 + d)).collect();
    assert_eq!(p.fonts[1].remap, pairs);
    assert!(p.fonts[0].remap.is_empty());
}

/// Leaf 0w3hq4 changed this test: a stored text in a declared font was
/// refused ("a stored text in a declared font"). A stored text's literal
/// runs are numbered in the game font where it is stored, so one shown in
/// a declared font ends in a remap whose pairs take every glyph the
/// program's stored texts hold into that font's numbers, as a hole's
/// digits are taken; talk numbers them too.
#[test]
fn a_stored_text_in_a_declared_font_ends_in_a_remap_of_its_glyphs() {
    let p = lowered(
        "var t: text = \"HI\"
scene S {
  text t at (0, 1) font talk
  loop { yield }
}
start S
",
    );
    let t = texts(&p);
    assert!(matches!(t[0][0], TextPiece::Stored { .. }), "{:?}", t[0]);
    assert_eq!(
        t[0].last(),
        Some(&TextPiece::Remap { run: 1 }),
        "{:?}",
        t[0]
    );
    // The game font's H 1 and I 2, then talk's H 3 and I 4.
    assert_eq!(p.font, vec!['H', 'I', 'H', 'I']);
    assert_eq!(p.fonts[1].remap, vec![(1, 3), (2, 4)]);
}

/// A template stored with a hole, shown in a declared font: its literal
/// runs and its hole's digits are remapped, the hole's digits from the
/// game font's numbers, which the hole routine writes.
#[test]
fn a_stored_template_with_a_hole_in_a_declared_font_remaps_its_digits_too() {
    let p = lowered(
        "var t: text = \"\"
scene S {
  t = \"N{n}\"
  text t at (0, 1) font talk
  loop { yield }
}
start S
",
    );
    let talk = &p.fonts[1];
    let mut froms: Vec<char> = talk
        .remap
        .iter()
        .map(|&(f, _)| p.font[usize::from(f) - 1])
        .collect();
    froms.sort_unstable();
    let want: Vec<char> = std::iter::once('N').chain('0'..='9').collect();
    let mut want_sorted = want.clone();
    want_sorted.sort_unstable();
    assert_eq!(froms, want_sorted);
    for &(_, to) in &talk.remap {
        assert!(
            (talk.first..talk.first + talk.len).contains(&u16::from(to)),
            "{to} is talk's"
        );
    }
}

/// A program that shows no stored text in a declared font keeps a remap
/// of its holes' digits alone (the pairs above are only where needed).
#[test]
fn a_stored_text_in_the_game_font_adds_nothing_to_a_declared_fonts_remap() {
    let p = lowered(
        "var t: text = \"HI\"
scene S {
  text t at (0, 0)
  text \"N{n}\" at (0, 1) font talk
  loop { yield }
}
start S
",
    );
    let talk = &p.fonts[1];
    assert!(
        talk.remap
            .iter()
            .all(|&(f, _)| p.font[usize::from(f) - 1].is_ascii_digit()),
        "{:?}",
        talk.remap
    );
}

/// A say of a stored text in a box in a variable font stays refused by
/// name: its wrap by the glyphs' widths at run time is not built
/// (ldh-gb textvar.asm types only texts wrapped at compile time).
#[test]
fn a_say_of_a_stored_text_in_a_variable_font_is_refused() {
    refused(
        "font big variable from \"assets/fonts/big.yaff\"
var t: text = \"N\"
scene S {
  messages rows 4 at row 14 font big
  await say t
}
start S
",
        "not a literal (a stored text)",
    );
}

/// A `say` of a stored text in a box in a declared font, laid out at
/// compile time for each descriptor (stored_says.rs): its pages are
/// numbered in the box's font.
#[test]
fn a_say_of_a_stored_text_in_a_boxs_declared_font_pages_in_it() {
    let p = lowered(
        "var t: text = \"HI\"
scene S {
  messages rows 2 at row 16 font talk
  t = \"IH\"
  await say t
  loop { yield }
}
start S
",
    );
    let TextWaitRun::Say(say) = &p.text_waits[0].run else {
        panic!("a say");
    };
    let talk = &p.fonts[1];
    let st = say.stored.as_ref().expect("a stored say");
    let lits: Vec<usize> = st
        .pages
        .iter()
        .flatten()
        .flatten()
        .map(|&(_, l)| l)
        .collect();
    assert!(!lits.is_empty());
    for l in lits {
        assert!(
            p.texts[l]
                .iter()
                .all(|&g| (talk.first..talk.first + talk.len).contains(&u16::from(g))),
            "page literal {l}: {:?}",
            p.texts[l]
        );
    }
}

/// A say in a box in a declared font: its pages, its blanking and its ▼
/// are numbered in the box's font.
#[test]
fn a_say_in_a_boxs_declared_font_is_numbered_in_it() {
    let p = lowered(
        "scene S {
  messages rows 2 at row 16 font talk
  text \"HI\" at (0, 0) on bg
  await say \"IH\"
  loop { yield }
}
start S
",
    );
    let TextWaitRun::Say(say) = &p.text_waits[0].run else {
        panic!("a say");
    };
    let talk = &p.fonts[1];
    assert_eq!(talk.font.as_deref(), Some("talk"));
    let in_talk = |lit: usize| {
        p.texts[lit]
            .iter()
            .all(|&g| (talk.first..talk.first + talk.len).contains(&u16::from(g)))
    };
    assert!(in_talk(say.blank), "the blanking");
    assert!(in_talk(say.more.1), "▼");
    assert!(
        say.pages.iter().flatten().all(|&(_, l)| in_talk(l)),
        "the pages"
    );
}

/// Leaf Wd6vYo changed this test: a box in a variable font was refused
/// until its say was built on the ROM; it now lowers to a site that types
/// into owned tiles (var_says.rs has the rest).
#[test]
fn a_box_in_a_variable_font_lowers_to_a_typed_say() {
    let p = lowered(
        "font big variable from \"assets/fonts/big.yaff\"
scene S {
  messages rows 4 at row 14 font big
  await say \"N\"
}
start S
",
    );
    let TextWaitRun::VarSay(say) = &p.text_waits[0].run else {
        panic!("a say in a variable font: {:?}", p.text_waits[0].run);
    };
    assert_eq!(say.rows.len(), 4);
    assert_eq!(p.owned.map(|o| o.len), Some(80));
}

/// The art a host converted: each declared font's tiles are its used
/// glyphs in number order, each row its ink in both bit planes (shade 3,
/// as the interpreter draws ink), a glyph the font lacks blank.
#[test]
fn a_declared_fonts_tiles_are_its_converted_glyphs() {
    let parses = vec![ldh_syntax::check("f.ldh", &format!("{HEAD}{SIDE_BY_SIDE}"))];
    let checked = ldh_check::check(&parses);
    let glyph = |key: &str, row: u8| FontArtGlyph {
        key: key.to_owned(),
        width: 8,
        rows: [row; 8],
    };
    let fonts = vec![FontArt {
        name: "talk".to_owned(),
        glyphs: vec![glyph("H", 0x81), glyph("!", 0x18)],
    }];
    let p = ldh_lower::lower_with_fonts(&checked, &[], &[], &[], &fonts).unwrap();
    assert_eq!(p.fonts[0].tiles, built_in_tiles("HI"), "ldh-std's glyphs");
    let tile = |row: u8| [row, row].repeat(8);
    // talk's '!', 'H', 'I' (no glyph: blank).
    assert_eq!(p.fonts[1].tiles, [tile(0x18), tile(0x81), tile(0)].concat());
}
