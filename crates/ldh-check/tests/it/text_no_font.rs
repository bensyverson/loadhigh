//! W-TEXT-NO-FONT (08; 05 ▸ Text and font; leaf LSaxRP): text drawn in
//! the game font where the manifest names none. ldh-std ships no glyphs
//! for a built-in font, so the ROM shows blank cells there, and the one
//! declared font the interpreter falls back on is not the ROM's. The
//! warning is once a program, at the first such statement.

fn warnings(src: &str) -> Vec<String> {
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
    checked
        .diagnostics
        .iter()
        .filter(|d| d.code.name() == "W-TEXT-NO-FONT")
        .map(|d| format!("{}:{} {}", d.primary.line, d.primary.col, d.message))
        .collect()
}

fn game(header: &str, items: &str, body: &str) -> String {
    format!(
        "game G {{ target: dmg, edition: 1{header} }}\n{items}scene S {{\n{body}\n  loop {{ yield }}\n}}\nstart S\n"
    )
}

const ARCADE: &str = "font arcade fixed from \"assets/fonts/arcade.yaff\"\n";

#[test]
fn a_text_with_no_game_font_is_warned_at_the_statement() {
    let got = warnings(&game("", "", "  text \"HI\" at (1, 1)"));
    assert_eq!(got.len(), 1, "{got:?}");
    assert!(got[0].starts_with("3:3 "), "{got:?}");
    assert!(got[0].contains("game G "), "names the game: {got:?}");
}

#[test]
fn a_center_and_a_menu_draw_in_the_game_font_too() {
    assert_eq!(warnings(&game("", "", "  center(\"PAUSED\", 8)")).len(), 1);
    let menu = "  let c = await menu [\"A\", \"B\"]\n  if c is .Back { goto S }";
    assert_eq!(warnings(&game("", "", menu)).len(), 1);
}

#[test]
fn it_is_once_a_program_at_the_first_site() {
    let body = "  text \"A\" at (1, 1)\n  center(\"B\", 8)\n  text \"C\" at (2, 2)";
    let got = warnings(&game("", "", body));
    assert_eq!(got.len(), 1, "{got:?}");
    assert!(got[0].starts_with("3:3 "), "{got:?}");
}

#[test]
fn a_game_font_silences_it() {
    let src = game(
        ", font: arcade",
        ARCADE,
        "  text \"HI\" at (1, 1)\n  center(\"X\", 8)",
    );
    assert!(warnings(&src).is_empty());
}

#[test]
fn a_text_naming_its_own_font_needs_no_game_font() {
    let src = game("", ARCADE, "  text \"HI\" at (1, 1) font arcade");
    assert!(warnings(&src).is_empty());
}

#[test]
fn a_program_that_draws_no_text_is_not_warned() {
    assert!(warnings(&game("", "", "  yield")).is_empty());
}

#[test]
fn a_say_is_warned_only_where_no_font_is_declared_to_name_in_its_box() {
    let say = "  messages rows 4 at row 14\n  await say \"Hello!\"";
    assert_eq!(warnings(&game("", "", say)).len(), 1);
    let boxed = "  messages rows 4 at row 14 font arcade\n  await say \"Hello!\"";
    assert!(warnings(&game("", ARCADE, boxed)).is_empty());
}
