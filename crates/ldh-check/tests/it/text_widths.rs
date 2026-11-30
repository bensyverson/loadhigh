//! W-TEXT-WRAPS, D-CHOICE-TOO-WIDE and W-CHOICE-WIDTH (08 Revision 1955
//! to 1957): a literal `say` or `dialog` line that wraps in the message
//! box, a menu item or dialog choice row that runs past the box's last
//! column, 19, and a choice item whose hole leaves its width unknown.
//!
//! A say's row is 18 glyphs from column 1, ▼'s column 19 (question 495
//! (a)). A menu or choice row has no ▼, so it may end in column 19. A menu
//! item takes its cursor's cell and its glyphs; a dialog's choices share
//! its last row, one blank cell between items.

use super::rv101_probes::{all, diags_files};

/// A scene with a message box whose body is `body`.
fn scene(body: &str) -> String {
    format!("scene S {{\n  messages rows 4 at row 14\n{body}  wait 9\n}}\nstart S\n")
}

fn with_globals(globals: &str, body: &str) -> String {
    format!("{globals}{}", scene(body))
}

fn xs(n: usize) -> String {
    "A".repeat(n)
}

/// The diagnostics of `code`, each as `line:col message`.
fn of_code(src: &str, code: &str) -> Vec<String> {
    diags_files(&[("t.ldh", src)])
        .iter()
        .filter(|d| d.code.name() == code)
        .map(|d| format!("{}:{} {}", d.primary.line, d.primary.col, d.message))
        .collect()
}

// ---- W-TEXT-WRAPS -----------------------------------------------------------

#[test]
fn a_say_line_of_nineteen_glyphs_warns_where_it_wraps() {
    let src = scene("  await say \"The woods are loud.\"\n");
    assert_eq!(
        all(&src),
        [
            "t.ldh:3:13 W-TEXT-WRAPS: say's line is 19 glyphs; in a fixed font a box row holds 18, so it wraps after \"The woods are\" (glyph 13)"
        ]
    );
}

#[test]
fn a_say_line_of_eighteen_glyphs_is_clean() {
    let src = scene("  await say \"The woods are lou\"\n");
    assert_eq!(all(&src), Vec::<String>::new(), "{:#?}", all(&src));
}

#[test]
fn a_say_line_with_no_space_wraps_after_the_last_glyph_that_fits() {
    let src = scene(&format!("  await say \"{}\"\n", xs(19)));
    assert_eq!(
        all(&src),
        [format!(
            "t.ldh:3:13 W-TEXT-WRAPS: say's line is 19 glyphs; in a fixed font a box row holds 18, so it wraps after \"{}\" (glyph 18)",
            xs(18)
        )]
    );
}

#[test]
fn a_say_template_is_not_judged() {
    let src = with_globals("var t: text\n", "  await say \"The woods are {t}.\"\n");
    assert_eq!(all(&src), Vec::<String>::new(), "{:#?}", all(&src));
}

#[test]
fn a_dialog_line_that_wraps_is_warned_of_too() {
    let src = scene("  await dialog \"The woods are loud.\"\n");
    assert_eq!(
        all(&src),
        [
            "t.ldh:3:16 W-TEXT-WRAPS: dialog's line is 19 glyphs; in a fixed font a box row holds 18, so it wraps after \"The woods are\" (glyph 13)"
        ]
    );
}

#[test]
fn a_say_that_wraps_in_a_task_is_warned_of() {
    let src = format!(
        "task talk() {{\n  await say \"The woods are loud.\"\n}}\n{}",
        scene("  await talk()\n")
    );
    assert_eq!(
        of_code(&src, "W-TEXT-WRAPS"),
        [
            "2:13 say's line is 19 glyphs; in a fixed font a box row holds 18, so it wraps after \"The woods are\" (glyph 13)"
        ]
    );
}

// ---- W-TEXT-WRAPS and the box\x27s font -----------------------------------------
//
// A variable font\x27s box wraps by glyph widths, which the checker has not
// got (it reads no asset), so its lines are not judged (issue He4afK).

const FONTS: &str = "font talk variable from \"assets/fonts/talk.yaff\"\nfont big fixed from \"assets/fonts/big.yaff\"\n";

const LONG: &str = "await say \"The woods are loud.\"";

fn boxed(name: &str, font: &str, body: &str) -> String {
    format!("scene {name} {{\n  messages rows 4 at row 14 font {font}\n  {body}\n  wait 9\n}}\n")
}

fn wraps(src: &str) -> Vec<String> {
    of_code(&format!("{FONTS}{src}start S\n"), "W-TEXT-WRAPS")
}

#[test]
fn a_say_in_a_variable_fonts_box_is_not_judged() {
    assert_eq!(wraps(&boxed("S", "talk", LONG)), Vec::<String>::new());
}

#[test]
fn a_dialog_in_a_variable_fonts_box_is_not_judged() {
    let src = boxed("S", "talk", "await dialog \"The woods are loud.\"");
    assert_eq!(wraps(&src), Vec::<String>::new());
}

#[test]
fn a_handlers_say_in_a_variable_fonts_box_is_not_judged() {
    let src = format!(
        "scene S {{\n  messages rows 4 at row 14 font talk\n  on press a {{\n    {LONG}\n  }}\n  loop {{ yield }}\n}}\n"
    );
    assert_eq!(wraps(&src), Vec::<String>::new());
}

#[test]
fn a_say_in_a_fixed_fonts_box_warns() {
    assert_eq!(wraps(&boxed("S", "big", LONG)).len(), 1);
}

#[test]
fn a_task_run_only_by_a_variable_fonts_box_is_not_judged() {
    let src = format!(
        "task talker() {{\n  {LONG}\n}}\n{}",
        boxed("S", "talk", "await talker()")
    );
    assert_eq!(wraps(&src), Vec::<String>::new());
}

#[test]
fn an_actor_spawned_only_in_a_variable_fonts_box_is_not_judged() {
    let src = format!(
        "actor A 8x8 {{\n  {LONG}\n  loop {{ yield }}\n}}\n{}",
        boxed("S", "talk", "spawn A(pos: (0, 0))")
    );
    assert_eq!(wraps(&src), Vec::<String>::new());
}

#[test]
fn a_task_run_by_a_variable_box_and_a_scene_with_no_box_is_not_judged() {
    let src = format!(
        "task talker() {{\n  {LONG}\n}}\n{}scene T {{\n  await talker()\n}}\n",
        boxed("S", "talk", "await talker()")
    );
    assert_eq!(wraps(&src), Vec::<String>::new());
}

/// Scenes of one layout, the variable box\x27s declared first, so the walk of
/// the first must not stand for the second.
#[test]
fn a_task_run_by_a_variable_box_and_a_fixed_one_warns_once() {
    for order in [["talk", "big"], ["big", "talk"]] {
        let src = format!(
            "task talker() {{\n  {LONG}\n}}\n{}{}",
            boxed("S", order[0], "await talker()"),
            boxed("T", order[1], "await talker()")
        );
        assert_eq!(wraps(&src).len(), 1, "{order:?}");
    }
}

#[test]
fn a_task_no_scene_runs_still_warns() {
    let src = format!(
        "task talker() {{\n  {LONG}\n}}\n{}",
        boxed("S", "talk", "wait 1")
    );
    assert_eq!(wraps(&src).len(), 1);
}

// ---- D-CHOICE-TOO-WIDE ------------------------------------------------------

#[test]
fn a_dialog_choice_row_that_runs_past_the_box_is_refused() {
    let src =
        scene("  let c = await dialog \"Why the hill?\" choice [\"TO LIGHT IT\", \"TO LOOK\"]\n");
    assert_eq!(
        of_code(&src, "D-CHOICE-TOO-WIDE"),
        [
            "3:63 dialog choice item \"TO LOOK\" is 7 glyphs wide and ends in column 21; a box row ends at column 19"
        ]
    );
}

#[test]
fn a_dialog_choice_row_that_fits_is_clean() {
    let src = scene("  let c = await dialog \"Why the hill?\" choice [\"LIGHT IT\", \"LOOK\"]\n");
    assert_eq!(all(&src), Vec::<String>::new(), "{:#?}", all(&src));
}

#[test]
fn a_dialog_choice_row_of_exactly_eighteen_cells_is_clean() {
    let src =
        scene("  let c = await dialog \"Why the hill?\" choice [\"LIGHT IT\", \"LOOK\", \"X\"]\n");
    assert_eq!(all(&src), Vec::<String>::new(), "{:#?}", all(&src));
}

#[test]
fn a_dialog_choice_row_that_ends_in_column_19_is_clean() {
    let src =
        scene("  let c = await dialog \"Why the hill?\" choice [\"BCDEFGHI\", \"JKLMNOPQ\"]\n");
    assert_eq!(all(&src), Vec::<String>::new(), "{:#?}", all(&src));
}

#[test]
fn a_dialog_choice_row_that_ends_in_column_20_is_refused() {
    let src =
        scene("  let c = await dialog \"Why the hill?\" choice [\"BCDEFGHI\", \"JKLMNOPQR\"]\n");
    assert_eq!(
        of_code(&src, "D-CHOICE-TOO-WIDE"),
        [
            "3:60 dialog choice item \"JKLMNOPQR\" is 9 glyphs wide and ends in column 20; a box row ends at column 19"
        ]
    );
}

#[test]
fn a_menu_item_past_the_boxes_last_column_is_refused() {
    let src = scene(&format!("  await menu [\"{}\"]\n", xs(19)));
    assert_eq!(
        of_code(&src, "D-CHOICE-TOO-WIDE"),
        [format!(
            "3:15 menu item \"{}\" is 19 glyphs wide and ends in column 20; a box row ends at column 19",
            xs(19)
        )]
    );
}

#[test]
fn a_menu_item_of_eighteen_glyphs_fits() {
    let src = scene(&format!("  await menu [\"{}\"]\n", xs(18)));
    assert_eq!(all(&src), Vec::<String>::new(), "{:#?}", all(&src));
}

#[test]
fn a_menu_at_a_cell_is_placed_by_the_writer() {
    let src = scene(&format!("  await menu [\"{}\"] at (1, 14)\n", xs(30)));
    assert_eq!(all(&src), Vec::<String>::new(), "{:#?}", all(&src));
}

#[test]
fn a_menu_in_a_scene_with_no_box_draws_on_the_background() {
    let src = format!(
        "scene S {{\n  await menu [\"{}\"]\n  wait 9\n}}\nstart S\n",
        xs(30)
    );
    assert_eq!(all(&src), Vec::<String>::new(), "{:#?}", all(&src));
}

#[test]
fn a_menu_in_a_task_called_from_a_boxed_scene_is_refused() {
    let src = format!(
        "task pick() {{\n  await menu [\"{}\"]\n}}\n{}",
        xs(30),
        scene("  await pick()\n")
    );
    assert_eq!(
        of_code(&src, "D-CHOICE-TOO-WIDE"),
        [format!(
            "2:15 menu item \"{}\" is 30 glyphs wide and ends in column 31; a box row ends at column 19",
            xs(30)
        )]
    );
}

#[test]
fn a_menu_in_a_task_called_only_from_an_unboxed_scene_is_clean() {
    let src = format!(
        "task pick() {{\n  await menu [\"{}\"]\n}}\nscene S {{\n  await pick()\n  wait 9\n}}\nstart S\n",
        xs(30)
    );
    assert_eq!(all(&src), Vec::<String>::new(), "{:#?}", all(&src));
}

#[test]
fn a_task_menu_with_a_hole_called_from_a_boxed_scene_is_warned_of() {
    let src = format!(
        "var t: text = \"X\"\ntask pick() {{\n  await menu [\"BUY {{t}}\"]\n}}\n{}",
        scene("  await pick()\n")
    );
    assert_eq!(
        of_code(&src, "W-CHOICE-WIDTH"),
        [
            "3:15 menu item \"BUY {t}\" has a hole, so whether it ends by a box row's last column, 19, is not known"
        ]
    );
}

#[test]
fn a_menu_in_an_actor_a_boxed_scene_spawns_is_refused() {
    let src = format!(
        "actor Talker 8x8 {{\n  await menu [\"{}\"]\n  loop {{ yield }}\n}}\n{}",
        xs(30),
        scene("  spawn Talker(pos: (0, 0))\n")
    );
    assert_eq!(
        of_code(&src, "D-CHOICE-TOO-WIDE"),
        [format!(
            "2:15 menu item \"{}\" is 30 glyphs wide and ends in column 31; a box row ends at column 19",
            xs(30)
        )]
    );
}

#[test]
fn a_dialog_choice_in_a_task_called_from_a_boxed_scene_is_refused() {
    let src = format!(
        "task ask() {{\n  let c = await dialog \"HI\" choice [\"TO LIGHT IT\", \"TO LOOK\"]\n}}\n{}",
        scene("  await ask()\n")
    );
    assert_eq!(
        of_code(&src, "D-CHOICE-TOO-WIDE"),
        [
            "2:52 dialog choice item \"TO LOOK\" is 7 glyphs wide and ends in column 21; a box row ends at column 19"
        ]
    );
}

#[test]
fn a_dialog_in_a_scene_with_no_box_is_not_judged() {
    // The run stops at the dialog (no box) as Unsupported, so its width is
    // moot; the checker does not refuse it (question 495).
    let src = "scene S {\n  let c = await dialog \"HI\" choice [\"TO LIGHT IT\", \"TO LOOK\"]\n  wait 9\n}\nstart S\n";
    assert_eq!(all(src), Vec::<String>::new(), "{:#?}", all(src));
}

#[test]
fn a_horizontal_menu_that_runs_past_the_box_is_refused() {
    let src = scene("  await menu [\"LIGHT IT\", \"LOOK OUT!\"] axis horizontal\n");
    assert_eq!(
        of_code(&src, "D-CHOICE-TOO-WIDE"),
        [
            "3:27 menu item \"LOOK OUT!\" is 9 glyphs wide and ends in column 20; a box row ends at column 19"
        ]
    );
}

#[test]
fn a_horizontal_menu_that_ends_in_column_19_is_clean() {
    let src = scene("  await menu [\"LIGHT IT\", \"LOOK OUT\"] axis horizontal\n");
    assert_eq!(all(&src), Vec::<String>::new(), "{:#?}", all(&src));
}

#[test]
fn a_known_width_template_label_is_refused() {
    let src = with_globals("var n: u8 = 1\n", "  await menu [\"{n:20}\"]\n");
    assert_eq!(
        of_code(&src, "D-CHOICE-TOO-WIDE"),
        [
            "4:15 menu item \"{n:20}\" is 20 glyphs wide and ends in column 21; a box row ends at column 19"
        ]
    );
}

// ---- W-CHOICE-WIDTH ---------------------------------------------------------

#[test]
fn a_menu_item_with_a_hole_is_warned_of() {
    let src = with_globals("var t: text\n", "  await menu [\"BUY {t}\"]\n");
    assert_eq!(
        of_code(&src, "W-CHOICE-WIDTH"),
        [
            "4:15 menu item \"BUY {t}\" has a hole, so whether it ends by a box row's last column, 19, is not known"
        ]
    );
}

#[test]
fn a_dialog_choice_with_a_hole_is_warned_of_once() {
    let src = with_globals(
        "var t: text\n",
        "  let c = await dialog \"Why?\" choice [\"YES\", \"{t}\"]\n",
    );
    assert_eq!(
        of_code(&src, "W-CHOICE-WIDTH"),
        [
            "4:46 dialog choice item \"{t}\" has a hole, so whether it ends by a box row's last column, 19, is not known"
        ]
    );
}

#[test]
fn a_menu_targets_is_not_judged() {
    let src = format!(
        "record Foe {{ name: text, hp: u8 }}\nvar foes: Foe[2] = [Foe(name: \"BAT\", hp: 1), Foe(name: \"RAT\", hp: 1)]\n{}",
        scene("  await menu targets foes\n")
    );
    assert_eq!(all(&src), Vec::<String>::new(), "{:#?}", all(&src));
}
