//! D-FONT-MISSING-GLYPH (08; 09 ▸ Fonts): a literal drawn in a declared
//! font that uses a glyph the font lacks. The glyph set is the converted
//! art's, which only a host that converts the game's art has, so the rule
//! is `ldh_check::missing_glyphs` over the checked program and the
//! converted fonts (08 Revision 1141); `ldh_check::check` reads no asset.

use ldh_ir::lir::{FontArt, FontArtGlyph};

/// `font` holding exactly `keys` (a character, or a glyph's name).
fn font(name: &str, keys: &[&str]) -> FontArt {
    FontArt {
        name: name.to_owned(),
        glyphs: keys
            .iter()
            .map(|k| FontArtGlyph {
                key: (*k).to_owned(),
                width: 8,
                rows: [0; 8],
            })
            .collect(),
    }
}

fn missing(src: &str, fonts: &[FontArt]) -> Vec<ldh_diag::Diagnostic> {
    let parses = [ldh_syntax::check("t.ldh", src)];
    assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
    let checked = ldh_check::check(&parses);
    let errors: Vec<_> = checked
        .diagnostics
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| format!("{} {}", d.code.name(), d.message))
        .collect();
    assert!(errors.is_empty(), "the program checks: {errors:?}");
    ldh_check::missing_glyphs(&checked, fonts)
}

const TALK: &str = "font talk fixed from \"assets/fonts/talk.yaff\"\n";

fn scene(settings: &str, body: &str) -> String {
    format!("{TALK}scene S {{\n{settings}{body}  loop {{ yield }}\n}}\nstart S\n")
}

fn talk() -> FontArt {
    font("talk", &["Q", "u", "é", "?", "H", "I", "\u{25BC}"])
}

#[test]
fn a_character_the_font_lacks_is_08s_example() {
    let src = scene("", "  text \"¿Qué?\" at (0, 0) on bg font talk\n");
    let d = missing(&src, &[talk()]);
    assert_eq!(d.len(), 1, "{d:?}");
    assert_eq!(d[0].code.name(), "D-FONT-MISSING-GLYPH");
    assert_eq!(d[0].message, "'¿' (U+00BF) is not in font talk");
    assert_eq!(
        d[0].remedy.as_deref(),
        Some(
            "draw it in assets/fonts/talk.yaff, or add it with gbcli font import FILE.bdf --chars"
        )
    );
    assert_eq!((d[0].primary.line, d[0].primary.col), (3, 8));
}

#[test]
fn the_remedys_form_the_glyph_drawn_is_clean() {
    let src = scene("", "  text \"¿Qué?\" at (0, 0) on bg font talk\n");
    let with = font("talk", &["¿", "Q", "u", "é", "?"]);
    assert!(missing(&src, &[with]).is_empty());
}

#[test]
fn each_glyph_once_per_font_at_the_first_string_that_uses_it() {
    let src = scene(
        "",
        "  text \"¿Qué?\" at (0, 0) on bg font talk\n  text \"¿¡Qué!?\" at (0, 1) on bg font talk\n",
    );
    let d = missing(&src, &[talk()]);
    let got: Vec<(&str, u32)> = d
        .iter()
        .map(|d| (d.message.as_str(), d.primary.line))
        .collect();
    assert_eq!(
        got,
        [
            ("'¿' (U+00BF) is not in font talk", 3),
            ("'¡' (U+00A1) is not in font talk", 4),
            ("'!' (U+0021) is not in font talk", 4),
        ]
    );
}

#[test]
fn a_space_and_a_line_break_need_no_glyph() {
    let src = scene("", "  text \"HI H\\nI\" at (0, 0) on bg font talk\n");
    assert!(missing(&src, &[talk()]).is_empty());
}

#[test]
fn a_templates_literal_parts_are_judged_and_its_holes_are_not() {
    let src = format!(
        "var n: u8 = 7\n{}",
        scene("", "  text \"H{n}!\" at (0, 0) on bg font talk\n")
    );
    let d = missing(&src, &[talk()]);
    let got: Vec<&str> = d.iter().map(|d| d.message.as_str()).collect();
    assert_eq!(got, ["'!' (U+0021) is not in font talk"]);
}

#[test]
fn a_say_and_a_dialog_draw_in_the_message_boxs_font() {
    let src = scene(
        "  messages rows 2 at row 16 font talk\n",
        "  await say \"HI!\"\n  let c = await dialog \"HI\" choice [\"HI\", \"OK\"]\n",
    );
    let d = missing(&src, &[talk()]);
    let got: Vec<&str> = d.iter().map(|d| d.message.as_str()).collect();
    assert_eq!(
        got,
        [
            "'!' (U+0021) is not in font talk",
            "'O' (U+004F) is not in font talk",
            "'K' (U+004B) is not in font talk",
        ]
    );
}

#[test]
fn text_menu_and_center_draw_in_the_declared_game_font() {
    let src = format!(
        "game G {{ target: dmg, edition: 1, font: talk }}\n{}",
        scene(
            "",
            "  text \"HI!\" at (0, 0) on bg\n  center(\"I?\", 4)\n  let c = await menu [\"H\", \"Z\"]\n",
        )
    );
    let d = missing(&src, &[talk()]);
    let got: Vec<&str> = d.iter().map(|d| d.message.as_str()).collect();
    assert_eq!(
        got,
        [
            "'!' (U+0021) is not in font talk",
            "'Z' (U+005A) is not in font talk",
        ]
    );
}

#[test]
fn a_named_glyph_the_font_lacks_names_the_nearest() {
    let src = scene("", "  text \"\\g{btn_x}\" at (0, 0) on bg font talk\n");
    let d = missing(&src, &[font("talk", &["btn_a", "btn_b", "H"])]);
    assert_eq!(d.len(), 1, "{d:?}");
    assert_eq!(
        d[0].message,
        "\\g{btn_x} names no glyph in font talk; nearest: btn_a, btn_b"
    );
    assert_eq!(
        d[0].remedy.as_deref(),
        Some(
            "draw it in assets/fonts/talk.yaff, or add it with gbcli font import FILE.bdf --chars"
        )
    );
}

#[test]
fn the_built_in_font_and_a_font_with_no_art_are_not_judged() {
    let built_in = format!(
        "{TALK}scene S {{\n  text \"¿?\" at (0, 0) on bg\n  loop {{ yield }}\n}}\nstart S\n"
    );
    assert!(missing(&built_in, &[talk()]).is_empty());
    let unconverted = scene("", "  text \"¿?\" at (0, 0) on bg font talk\n");
    assert!(missing(&unconverted, &[]).is_empty());
}

#[test]
fn two_fonts_are_judged_each_by_its_own_glyphs() {
    let src = format!(
        "font big fixed from \"art/big.yaff\"\n{}",
        scene(
            "",
            "  text \"HI\" at (0, 0) on bg font talk\n  text \"HI\" at (0, 1) on bg font big\n",
        )
    );
    let d = missing(&src, &[talk(), font("big", &["H"])]);
    assert_eq!(d.len(), 1, "{d:?}");
    assert_eq!(d[0].message, "'I' (U+0049) is not in font big");
    assert_eq!(
        d[0].remedy.as_deref(),
        Some("draw it in art/big.yaff, or add it with gbcli font import FILE.bdf --chars")
    );
}

#[test]
fn a_refused_program_is_not_judged() {
    let src = scene("", "  text \"¿\" at (0, 0) on bg font talk\n  x = 1\n");
    let parses = [ldh_syntax::check("t.ldh", &src)];
    let checked = ldh_check::check(&parses);
    assert!(checked.runnable().is_none());
    assert!(ldh_check::missing_glyphs(&checked, &[talk()]).is_empty());
}
