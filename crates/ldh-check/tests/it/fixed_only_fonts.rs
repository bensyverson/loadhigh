//! D-VARIABLE-FONT-FIXED-ONLY and D-SPEED-FIXED-FONT (04 §7 ▸ Fonts in
//! text; 08). A variable font may not draw a HUD's rows, a `text` template
//! with holes, or the game font; a `speed` on `text` in a fixed font is
//! refused, since fixed text draws at once. `say` types at its speed in
//! either kind of font.

const FONTS: &str = "font talk variable from \"assets/fonts/talk.yaff\"\nfont digits fixed from \"assets/fonts/digits.yaff\"\n";

fn diags(src: &str) -> Vec<ldh_diag::Diagnostic> {
    let src = format!("{FONTS}{src}");
    let parses = [ldh_syntax::check("t.ldh", &src)];
    assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
    ldh_check::check(&parses).diagnostics
}

fn codes(src: &str) -> Vec<String> {
    diags(src)
        .iter()
        .map(|d| d.code.name().to_owned())
        .collect()
}

fn of(src: &str, code: &str) -> Vec<ldh_diag::Diagnostic> {
    diags(src)
        .into_iter()
        .filter(|d| d.code.name() == code)
        .collect()
}

const FIXED_ONLY: &str = "D-VARIABLE-FONT-FIXED-ONLY";
const SPEED: &str = "D-SPEED-FIXED-FONT";

fn scene(settings: &str, body: &str) -> String {
    format!("var score: u16 = 0\nscene S {{\n{settings}{body}  loop {{ yield }}\n}}\nstart S\n")
}

// ---- D-VARIABLE-FONT-FIXED-ONLY: a HUD's rows --------------------------------

#[test]
fn text_in_a_bottom_huds_rows_in_a_variable_font_is_08s_example() {
    let src = scene(
        "  hud bottom 2\n",
        "  text \"LIVES\" at (1, 16) font talk\n",
    );
    let d = of(&src, FIXED_ONLY);
    assert_eq!(d.len(), 1, "{:?}", codes(&src));
    assert_eq!(
        d[0].message,
        "text \"LIVES\" at (1, 16) is in hud bottom 2's rows; HUD text takes a fixed font, and talk is variable"
    );
    assert_eq!(
        d[0].remedy.as_deref(),
        Some("draw it in a fixed font: font digits fixed")
    );
    assert_eq!(d[0].primary.line, 6);
    assert_eq!(codes(&src), [FIXED_ONLY]);
}

#[test]
fn the_remedys_fixed_font_in_a_huds_rows_is_clean() {
    let src = scene(
        "  hud bottom 2\n",
        "  text \"LIVES\" at (1, 16) font digits\n",
    );
    assert!(codes(&src).is_empty(), "{:?}", codes(&src));
}

#[test]
fn a_top_huds_rows_and_its_overlay_rows_are_hud_rows() {
    let top = scene(
        "  hud top 2\n",
        "  text \"LIVES\" at (1, 1) on fixed font talk\n",
    );
    let d = of(&top, FIXED_ONLY);
    assert_eq!(d.len(), 1, "{:?}", codes(&top));
    assert!(
        d[0].message.contains("is in hud top 2's rows;"),
        "{}",
        d[0].message
    );
    let overlay = scene(
        "  hud top 1 overlay 16\n",
        "  text \"LIVES\" at (1, 16) on fixed font talk\n",
    );
    let d = of(&overlay, FIXED_ONLY);
    assert_eq!(d.len(), 1, "{:?}", codes(&overlay));
    assert!(
        d[0].message
            .contains("is in the overlay rows of hud top 1;"),
        "{}",
        d[0].message
    );
}

#[test]
fn a_variable_font_in_the_message_boxs_rows_or_on_bg_is_no_hud_text() {
    let messages = scene(
        "  hud top 1\n  messages rows 4 at row 14\n",
        "  text \"Hi\" at (1, 15) on fixed font talk\n",
    );
    assert!(codes(&messages).is_empty(), "{:?}", codes(&messages));
    let bg = scene("  hud top 2\n", "  text \"Hi\" at (1, 1) on bg font talk\n");
    assert!(codes(&bg).is_empty(), "{:?}", codes(&bg));
}

#[test]
fn a_constant_row_named_by_a_top_level_let_is_judged() {
    let src = format!(
        "let ROW = 17\n{}",
        scene(
            "  hud bottom 2\n",
            "  text \"LIVES\" at (1, ROW) font talk\n"
        )
    );
    assert_eq!(of(&src, FIXED_ONLY).len(), 1, "{:?}", codes(&src));
}

#[test]
fn in_a_handler_of_the_scene_it_is_judged() {
    let src = scene(
        "  hud bottom 2\n  on press a {\n    text \"LIVES\" at (1, 16) font talk\n  }\n",
        "",
    );
    assert_eq!(of(&src, FIXED_ONLY).len(), 1, "{:?}", codes(&src));
}

// ---- D-VARIABLE-FONT-FIXED-ONLY: a template with holes -----------------------

#[test]
fn a_text_template_with_a_hole_in_a_variable_font_is_refused() {
    let src = scene("", "  text \"SCORE {score}\" at (1, 0) font talk\n");
    let d = of(&src, FIXED_ONLY);
    assert_eq!(d.len(), 1, "{:?}", codes(&src));
    assert_eq!(
        d[0].message,
        "the hole {score} is in text \"SCORE {score}\" at (1, 0); a changed hole would redraw every tile the text touches, and talk is variable"
    );
    assert_eq!(
        d[0].remedy.as_deref(),
        Some("draw it in a fixed font: font digits fixed")
    );
    assert_eq!(codes(&src), [FIXED_ONLY]);
}

#[test]
fn the_template_in_a_fixed_font_or_a_literal_in_a_variable_one_is_clean() {
    let fixed = scene("", "  text \"SCORE {score}\" at (1, 0) font digits\n");
    assert!(codes(&fixed).is_empty(), "{:?}", codes(&fixed));
    let literal = scene("", "  text \"SCORE\" at (1, 0) font talk\n");
    assert!(codes(&literal).is_empty(), "{:?}", codes(&literal));
}

#[test]
fn a_say_template_with_holes_in_a_variable_box_is_clean() {
    let src = scene(
        "  messages rows 4 at row 14 font talk\n",
        "  await say \"SCORE {score}\"\n",
    );
    assert!(codes(&src).is_empty(), "{:?}", codes(&src));
}

#[test]
fn with_no_fixed_font_declared_the_remedy_names_one_to_declare() {
    let src = "font talk variable from \"assets/fonts/talk.yaff\"\nvar score: u16 = 0\nscene S {\n  text \"{score}\" at (1, 0) font talk\n  loop { yield }\n}\nstart S\n";
    let parses = [ldh_syntax::check("t.ldh", src)];
    let d: Vec<_> = ldh_check::check(&parses)
        .diagnostics
        .into_iter()
        .filter(|d| d.code.name() == FIXED_ONLY)
        .collect();
    assert_eq!(d.len(), 1);
    assert_eq!(
        d[0].remedy.as_deref(),
        Some("draw it in a fixed font: font NAME fixed")
    );
}

// ---- D-VARIABLE-FONT-FIXED-ONLY: the game font -------------------------------

#[test]
fn a_variable_game_font_is_refused_at_the_manifest() {
    let src = format!("game Demo {{ font: talk }}\n{}", scene("", ""));
    let d = of(&src, FIXED_ONLY);
    assert_eq!(d.len(), 1, "{:?}", codes(&src));
    assert_eq!(
        d[0].message,
        "font: talk is in game Demo; menu, center and every text with no font clause draw in the game font, which takes a fixed font, and talk is variable"
    );
    assert_eq!(d[0].primary.line, 3);
    assert_eq!(codes(&src), [FIXED_ONLY]);
}

#[test]
fn a_fixed_game_font_is_clean() {
    let src = format!("game Demo {{ font: digits }}\n{}", scene("", ""));
    assert!(codes(&src).is_empty(), "{:?}", codes(&src));
}

// ---- D-VARIABLE-FONT-FIXED-ONLY: a dialog's choice ---------------------------

const BOX: &str = "  messages rows 2 at row 16 font talk\n";
const FIXED_BOX: &str = "  messages rows 2 at row 16 font digits\n";
const CHOICE: &str = "  await dialog \"Go?\" choice [\"Y\", \"N\"]\n";
const REMEDY: &str = "give scene S's message box a fixed font (dropping font talk leaves it the game font), or drop the choice";

#[test]
fn a_dialogs_choice_in_a_variable_box_is_refused() {
    let src = scene(BOX, CHOICE);
    let d = of(&src, FIXED_ONLY);
    assert_eq!(d.len(), 1, "{:?}", codes(&src));
    assert_eq!(
        d[0].message,
        "choice [\"Y\", \"N\"] is in scene S's message box; a dialog's choice is drawn in fixed-font cells, and talk is variable"
    );
    assert_eq!(d[0].remedy.as_deref(), Some(REMEDY));
    assert_eq!(d[0].primary.line, 6);
    assert_eq!(codes(&src), [FIXED_ONLY]);
}

#[test]
fn the_remedys_boxes_and_a_dialog_with_no_choice_are_clean() {
    for (settings, body) in [
        (FIXED_BOX, CHOICE),
        ("  messages rows 2 at row 16\n", CHOICE),
        (BOX, "  await dialog \"Go?\"\n"),
        (BOX, "  await say \"Go?\"\n"),
    ] {
        let src = scene(settings, body);
        assert!(
            codes(&src).is_empty(),
            "{settings}{body}: {:?}",
            codes(&src)
        );
    }
}

#[test]
fn a_kept_choice_and_one_in_a_handler_are_refused() {
    for body in [
        "  let c = await dialog \"Go?\" choice [\"Y\", \"N\"]\n",
        "  on press b { await dialog \"Go?\" choice [\"Y\", \"N\"] }\n",
    ] {
        let src = scene(BOX, body);
        assert_eq!(of(&src, FIXED_ONLY).len(), 1, "{body}: {:?}", codes(&src));
    }
}

/// A task's or an actor's dialog draws in the box of the scene running it.
#[test]
fn a_choice_in_a_task_or_an_actor_the_scene_runs_is_refused_once() {
    let ask = "await dialog \"Go?\" choice [\"Y\", \"N\"]";
    let task = format!(
        "task ask() {{ {ask} }}\ntask outer() {{ await ask() }}\nscene S {{\n{BOX}  await outer()\n  await ask()\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let actor = format!(
        "actor A 8x8 {{ {ask} }}\nscene S {{\n{BOX}  spawn A()\n  loop {{ yield }}\n}}\nstart S\n"
    );
    for src in [task, actor] {
        let d = of(&src, FIXED_ONLY);
        assert_eq!(d.len(), 1, "{src}: {:?}", codes(&src));
        assert!(
            d[0].message.contains("is in scene S's message box"),
            "{}",
            d[0].message
        );
    }
}

/// Code a fixed box and a variable one both run is refused for the variable
/// one, once, however many variable boxes run it.
#[test]
fn a_task_shared_with_a_fixed_box_is_refused_for_the_variable_one() {
    let src = format!(
        "task ask() {{ await dialog \"Go?\" choice [\"Y\", \"N\"] }}\nscene F {{\n{FIXED_BOX}  await ask()\n  goto V\n}}\nscene V {{\n{BOX}  await ask()\n  goto W\n}}\nscene W {{\n{BOX}  await ask()\n  goto F\n}}\nstart F\n"
    );
    let d = of(&src, FIXED_ONLY);
    assert_eq!(d.len(), 1, "{:?}", codes(&src));
    assert!(
        d[0].message.contains("is in scene V's message box"),
        "{}",
        d[0].message
    );
}

#[test]
fn a_choice_no_variable_box_runs_is_clean() {
    let src = format!(
        "task ask() {{ await dialog \"Go?\" choice [\"Y\", \"N\"] }}\ntask never() {{ await dialog \"No?\" choice [\"Y\", \"N\"] }}\nactor A 8x8 {{ await dialog \"A?\" choice [\"Y\", \"N\"] }}\nscene F {{\n{FIXED_BOX}  spawn A()\n  await ask()\n  goto V\n}}\nscene V {{\n{BOX}  await say \"HI\"\n  goto F\n}}\nstart F\n"
    );
    assert!(of(&src, FIXED_ONLY).is_empty(), "{:?}", codes(&src));
}

// ---- D-SPEED-FIXED-FONT ------------------------------------------------------

#[test]
fn a_speed_on_text_in_a_fixed_font_is_08s_example() {
    let src = scene("", "  text \"PAUSE\" at (7, 8) font digits speed 2\n");
    let d = of(&src, SPEED);
    assert_eq!(d.len(), 1, "{:?}", codes(&src));
    assert_eq!(
        d[0].message,
        "text \"PAUSE\" at (7, 8) has speed 2, but it draws in fixed font digits, which draws at once"
    );
    assert_eq!(
        d[0].remedy.as_deref(),
        Some("drop speed 2, or draw the text in a variable font")
    );
    assert_eq!(codes(&src), [SPEED]);
}

#[test]
fn the_remedys_forms_are_clean() {
    let dropped = scene("", "  text \"PAUSE\" at (7, 8) font digits\n");
    assert!(codes(&dropped).is_empty(), "{:?}", codes(&dropped));
    let variable = scene("", "  text \"PAUSE\" at (7, 8) font talk speed 2\n");
    assert!(codes(&variable).is_empty(), "{:?}", codes(&variable));
}

#[test]
fn speed_max_in_a_fixed_font_is_refused() {
    let src = scene("", "  text \"PAUSE\" at (7, 8) font digits speed max\n");
    let d = of(&src, SPEED);
    assert_eq!(d.len(), 1, "{:?}", codes(&src));
    assert!(d[0].message.contains("has speed max,"), "{}", d[0].message);
    assert_eq!(
        d[0].remedy.as_deref(),
        Some("drop speed max, or draw the text in a variable font")
    );
}

#[test]
fn a_speed_in_the_built_in_game_font_is_refused() {
    let src = scene("", "  text \"PAUSE\" at (7, 8) speed 2\n");
    let d = of(&src, SPEED);
    assert_eq!(d.len(), 1, "{:?}", codes(&src));
    assert_eq!(
        d[0].message,
        "text \"PAUSE\" at (7, 8) has speed 2, but it draws in the built-in game font, which is fixed and draws at once"
    );
}

#[test]
fn a_speed_in_a_declared_fixed_game_font_names_it() {
    let src = format!(
        "game Demo {{ font: digits }}\n{}",
        scene("", "  text \"PAUSE\" at (7, 8) speed 2\n")
    );
    let d = of(&src, SPEED);
    assert_eq!(d.len(), 1, "{:?}", codes(&src));
    assert!(
        d[0].message
            .ends_with("fixed font digits, which draws at once"),
        "{}",
        d[0].message
    );
}

#[test]
fn a_say_speed_in_a_fixed_box_is_clean() {
    let src = scene(
        "  messages rows 4 at row 14 font digits\n",
        "  await say \"Hi\" speed 2\n",
    );
    assert!(codes(&src).is_empty(), "{:?}", codes(&src));
}

// ---- beside another error (owners.rs ▸ merge) --------------------------------

/// D-COUNT-RANGE is a CST pass's (counts.rs): an elaborator report of a
/// code no judge owns would vanish beside it.
#[test]
fn each_is_reported_beside_another_error() {
    let src = scene(
        "  hud bottom 2\n  messages rows 4 at row 10\n",
        "  text \"LIVES\" at (1, 16) font talk\n  text \"{score}\" at (1, 0) on bg font talk\n  text \"PAUSE\" at (7, 8) on bg font digits speed 2\n  await say \"x\" speed 0\n",
    );
    let got = codes(&src);
    assert!(got.contains(&"D-COUNT-RANGE".to_owned()), "{got:?}");
    assert_eq!(of(&src, FIXED_ONLY).len(), 2, "{got:?}");
    assert_eq!(of(&src, SPEED).len(), 1, "{got:?}");
    let game = format!(
        "game Demo {{ font: talk }}\n{}",
        scene(
            "  messages rows 4 at row 10\n",
            "  await say \"x\" speed 0\n"
        )
    );
    let got = codes(&game);
    assert!(got.contains(&"D-COUNT-RANGE".to_owned()), "{got:?}");
    assert_eq!(of(&game, FIXED_ONLY).len(), 1, "{got:?}");
}
