//! The suggestions of the diagnostics audit ▸ Part 1 §8, Templates, text
//! and fonts: each is left by plain `ldh fix`, applied by `--all`, and the
//! game then checks (and lints) without its code.

use ldh_diag::Code;

use crate::support::{suggested, suggestions_of};

#[test]
fn a_stored_holes_value_is_hoisted_into_a_let() {
    let src =
        "var atk: u8 = 3\nscene Main {\n  let msg = \"Hit for {atk * 2}!\"\n  await say msg\n}\n";
    assert_eq!(
        suggested(Code::TemplateHoleNotAddressable, src),
        "var atk: u8 = 3\nscene Main {\n  let hole = atk * 2\n  let msg = \"Hit for {hole}!\"\n  await say msg\n}\n"
    );
}

#[test]
fn two_holes_of_one_statement_take_two_names() {
    let src = "var atk: u8 = 3\nscene Main {\n  let msg = \"{atk * 2} and {atk + 1}\"\n  await say msg\n}\n";
    assert_eq!(
        suggested(Code::TemplateHoleNotAddressable, src),
        "var atk: u8 = 3\nscene Main {\n  let hole = atk * 2\n  let hole2 = atk + 1\n  let msg = \"{hole} and {hole2}\"\n  await say msg\n}\n"
    );
}

#[test]
fn a_hoisted_name_is_one_the_game_does_not_use() {
    let src = "var hole: u8 = 3\nscene Main {\n  let msg = \"{hole * 2}\"\n  await say msg\n}\n";
    assert_eq!(
        suggested(Code::TemplateHoleNotAddressable, src),
        "var hole: u8 = 3\nscene Main {\n  let hole2 = hole * 2\n  let msg = \"{hole2}\"\n  await say msg\n}\n"
    );
}

#[test]
fn a_top_level_templates_hole_takes_no_let() {
    // No `let` can stand before a top-level declaration (rulings ▸
    // Forty-seventh round 6).
    let src = "var atk: u8 = 3\nvar msg: text = \"{atk * 2}\"\nscene Main { await say msg }\n";
    assert_eq!(suggestions_of(Code::TemplateHoleNotAddressable, src), 0);
}

#[test]
fn an_unnamed_rows_hole_shows_its_number() {
    let src = "record R { hp: u8 }\ntable cs: R (hp) {\n  BAT: 3\n  4\n}\nproc show(r: cs.Row) { text \"{r}\" at (0, 0) }\nscene Main { show(cs.BAT) }\n";
    assert_eq!(
        suggested(Code::HoleRowUnnamed, src),
        "record R { hp: u8 }\ntable cs: R (hp) {\n  BAT: 3\n  4\n}\nproc show(r: cs.Row) { text \"{r as u8}\" at (0, 0) }\nscene Main { show(cs.BAT) }\n"
    );
}

#[test]
fn a_blit_past_the_maps_edge_starts_at_the_last_column_that_fits() {
    let src = "picture full 160x16 from \"full.png\"\nscene Main { blit(full, 13, 0) }\n";
    assert_eq!(
        suggested(Code::BlitOutsideMap, src),
        "picture full 160x16 from \"full.png\"\nscene Main { blit(full, 12, 0) }\n"
    );
}

#[test]
fn a_blit_from_a_named_constant_takes_no_edit() {
    let src = "let COL: u8 = 13\npicture full 160x16 from \"full.png\"\nscene Main { blit(full, COL, 0) }\n";
    assert_eq!(suggestions_of(Code::BlitOutsideMap, src), 0);
}

fn stage(hud: &str, text: &str) -> String {
    format!("scene Stage {{\n  {hud}\n  {text}\n  loop {{ yield }}\n}}\nstart Stage\n")
}

#[test]
fn a_fixed_text_below_a_top_hud_declares_its_row_in_the_overlay() {
    let src = stage("hud top 1", "text \"HI\" at (0, 9) on fixed");
    assert_eq!(
        suggested(Code::FixedRowUndeclared, &src),
        stage("hud top 1 overlay 9", "text \"HI\" at (0, 9) on fixed")
    );
}

#[test]
fn a_hud_with_an_overlay_takes_no_second() {
    let src = stage("hud top 1 overlay 4", "text \"HI\" at (0, 9) on fixed");
    assert_eq!(suggestions_of(Code::FixedRowUndeclared, &src), 0);
}

const FONTS: &str = "font talk variable from \"assets/fonts/talk.yaff\"\nfont digits fixed from \"assets/fonts/digits.yaff\"\n";

#[test]
fn a_huds_text_in_a_variable_font_switches_to_the_one_fixed_font() {
    let src = format!(
        "{FONTS}scene S {{\n  hud bottom 2\n  text \"LIVES\" at (1, 16) font talk\n  loop {{ yield }}\n}}\nstart S\n"
    );
    assert_eq!(
        suggested(Code::VariableFontFixedOnly, &src),
        src.replace("font talk\n  loop", "font digits\n  loop")
    );
}

#[test]
fn a_variable_game_font_switches_to_the_one_fixed_font() {
    let src = format!(
        "game G {{ target: dmg, edition: 1, font: talk }}\n{FONTS}scene S {{ loop {{ yield }} }}\nstart S\n"
    );
    assert_eq!(
        suggested(Code::VariableFontFixedOnly, &src),
        src.replace("font: talk", "font: digits")
    );
}

#[test]
fn two_fixed_fonts_leave_the_choice_to_the_author() {
    let src = format!(
        "{FONTS}font big fixed from \"assets/fonts/big.yaff\"\nscene S {{\n  hud bottom 2\n  text \"LIVES\" at (1, 16) font talk\n  loop {{ yield }}\n}}\nstart S\n"
    );
    assert_eq!(suggestions_of(Code::VariableFontFixedOnly, &src), 0);
}

fn scrolling(hud: &str, text: &str) -> String {
    format!(
        "game G {{ target: dmg, edition: 1 }}\nscene Stage {{\n  {hud}\n  {text}\n  loop {{\n    camera.x += 1\n    wait 1\n  }}\n}}\nstart Stage\n"
    )
}

#[test]
fn text_on_bg_in_a_declared_row_moves_to_the_fixed_layer() {
    let src = scrolling("hud bottom 2", "text \"PAUSE\" at (7, 16) on bg");
    assert_eq!(
        suggested(Code::TextOnBgScrolling, &src),
        scrolling("hud bottom 2", "text \"PAUSE\" at (7, 16) on fixed")
    );
}

#[test]
fn text_on_bg_leaves_the_words_on_bg_in_its_string_alone() {
    let src = scrolling("hud bottom 2", "text \"hide on bg\" at (7, 16) on bg");
    assert_eq!(
        suggested(Code::TextOnBgScrolling, &src),
        scrolling("hud bottom 2", "text \"hide on bg\" at (7, 16) on fixed")
    );
}

#[test]
fn text_on_bg_in_an_undeclared_row_takes_no_edit() {
    // On fixed it would be D-FIXED-ROW-UNDECLARED.
    let src = scrolling("hud bottom 2", "text \"PAUSE\" at (7, 8) on bg");
    assert_eq!(suggestions_of(Code::TextOnBgScrolling, &src), 0);
}
