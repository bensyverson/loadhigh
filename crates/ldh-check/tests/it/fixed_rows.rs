//! The fixed layer shows only its declared rows (rulings ▸ Ninety-second
//! round 6, question 579 (b); 04 §7 Revision 251; 08 Revision 242):
//! D-FIXED-ROW-UNDECLARED, once D-TEXT-BELOW-HUD, refuses a `text` and a
//! `menu` drawing on the fixed layer at a constant row outside every row
//! the scene declares, in any scene with a fixed layer: a top HUD (with its
//! overlay), a bottom HUD, a message box. hud_overlay.rs holds the top
//! HUD's cases; these are the rest; fixed_row_reach.rs holds a proc's, a
//! task's and an actor's. What the checker cannot see (a row known at run
//! time, a `menu targets`) is the interpreter's debug check
//! `fixed_row_undeclared`.

use super::rv101_probes::{all, diags_files};

fn remedy(src: &str) -> Option<String> {
    diags_files(&[("t.ldh", src)])
        .first()
        .and_then(|d| d.remedy.clone())
}

fn scene(settings: &str, body: &str) -> String {
    format!("scene S {{\n{settings}  wait 1\n{body}  wait 1\n}}\nstart S\n")
}

fn clean(src: &str) {
    assert_eq!(all(src), Vec::<String>::new(), "{src}");
}

// ---- text ------------------------------------------------------------------

/// A text with no `on` goes to the fixed layer beside a bottom HUD (04 §7),
/// where only the HUD's rows show.
#[test]
fn a_text_above_a_bottom_hud_is_refused() {
    let src = scene("  hud bottom 2\n", "  text \"X\" at (0, 3)\n");
    assert_eq!(
        all(&src),
        [
            "t.ldh:4:19 D-FIXED-ROW-UNDECLARED: text at row 3 is on the fixed layer, outside the rows scene S declares (rows 16 to 17), so it never shows"
        ]
    );
    assert_eq!(
        remedy(&src).as_deref(),
        Some("move it into a declared row, or draw the text on bg")
    );
}

#[test]
fn a_text_on_fixed_outside_a_message_box_is_refused() {
    let src = scene(
        "  messages rows 4 at row 14\n",
        "  text \"X\" at (0, 9) on fixed\n",
    );
    assert_eq!(
        all(&src),
        [
            "t.ldh:4:19 D-FIXED-ROW-UNDECLARED: text at row 9 is on the fixed layer, outside the rows scene S declares (rows 14 to 17), so it never shows"
        ]
    );
}

#[test]
fn a_text_in_a_bottom_hud_or_a_box_or_on_bg_is_clean() {
    clean(&scene("  hud bottom 2\n", "  text \"X\" at (0, 16)\n"));
    clean(&scene("  hud bottom 2\n", "  text \"X\" at (0, 3) on bg\n"));
    clean(&scene(
        "  messages rows 4 at row 14\n",
        "  text \"X\" at (1, 17) on fixed\n",
    ));
}

/// The rows named are every row the scene declares, runs joined.
#[test]
fn the_message_names_every_declared_row() {
    let src = scene(
        "  hud top 1 overlay 9..11\n  hud bottom 2\n",
        "  text \"X\" at (0, 5)\n",
    );
    let got = all(&src);
    assert_eq!(got.len(), 1, "{got:?}");
    assert!(got[0].contains("(rows 0, 9 to 10 and 16 to 17)"), "{got:?}");
}

/// A scene with no fixed layer is not judged: a text there draws on the
/// background unless it says `on fixed`.
#[test]
fn a_scene_with_no_fixed_layer_is_not_judged() {
    clean(&scene("", "  text \"X\" at (0, 3)\n"));
}

// ---- menu ------------------------------------------------------------------

/// A menu draws on the layer a text without `on` takes (04 §9), so below
/// a top HUD it is judged as a text is, at its `at` row.
#[test]
fn a_menu_below_a_top_hud_is_refused() {
    let src = scene(
        "  hud top 1\n",
        "  let c = await menu [\"A\", \"B\"] at (0, 9)\n",
    );
    assert_eq!(
        all(&src),
        [
            "t.ldh:4:40 D-FIXED-ROW-UNDECLARED: menu at row 9 is on the fixed layer, outside the rows scene S declares (row 0), so it never shows"
        ]
    );
    assert_eq!(
        remedy(&src).as_deref(),
        Some(
            "move it into a declared row with at, or declare row 9 in the HUD's overlay, hud top 1 overlay 9"
        )
    );
}

/// With no `at` and no box a menu draws from (0, 0), an item a row: the
/// first item below the HUD is refused, at the menu.
#[test]
fn a_menus_item_below_a_top_hud_is_refused() {
    let src = scene("  hud top 1\n", "  let c = await menu [\"A\", \"B\"]\n");
    assert_eq!(
        all(&src),
        [
            "t.ldh:4:17 D-FIXED-ROW-UNDECLARED: menu item 2 at row 1 is on the fixed layer, outside the rows scene S declares (row 0), so it never shows"
        ]
    );
}

/// Across, every item is on its one row.
#[test]
fn a_menu_across_a_huds_row_is_clean() {
    clean(&scene(
        "  hud top 1\n",
        "  let c = await menu [\"A\", \"B\"] axis horizontal\n",
    ));
}

/// With no `at`, a menu draws from the box's first row; an item past the
/// box's last row is refused.
#[test]
fn a_menu_in_a_box_is_clean_and_one_past_it_is_refused() {
    let settings = "  messages rows 2 at row 16\n";
    clean(&scene(settings, "  let c = await menu [\"A\", \"B\"]\n"));
    let got = all(&scene(
        settings,
        "  let c = await menu [\"A\", \"B\", \"C\"]\n",
    ));
    assert_eq!(got.len(), 1, "{got:?}");
    assert!(
        got[0].contains("D-FIXED-ROW-UNDECLARED: menu item 3 at row 18"),
        "{got:?}"
    );
    assert_eq!(
        remedy(&scene(
            settings,
            "  let c = await menu [\"A\", \"B\", \"C\"]\n"
        ))
        .as_deref(),
        Some("draw it in a declared row with at (x, y)")
    );
}

#[test]
fn a_menu_above_a_bottom_hud_is_refused() {
    let src = scene(
        "  hud bottom 2\n",
        "  let c = await menu [\"A\"] at (0, 4)\n",
    );
    let got = all(&src);
    assert_eq!(got.len(), 1, "{got:?}");
    assert!(
        got[0].contains("D-FIXED-ROW-UNDECLARED: menu at row 4"),
        "{got:?}"
    );
}

/// A row known at run time is no constant, and a `menu targets` has no
/// count of items: each is the interpreter's debug check. A menu in a task
/// is judged by the scene that awaits it (leaf `WnX6Em`, fixed_row_reach.rs):
/// this test held it clean while the checker judged a scene's own bodies
/// only.
#[test]
fn what_the_checker_cannot_see_in_a_menu_is_left_to_the_debug_check() {
    clean(&scene(
        "  hud top 1\n  r: u8 = 9\n",
        "  let c = await menu [\"A\"] at (0, r)\n",
    ));
    let task = all(
        "task pick() { let c = await menu [\"A\", \"B\"] at (0, 9) }\nscene S {\n  hud top 1\n  await pick()\n  wait 9\n}\nstart S\n",
    );
    assert_eq!(task.len(), 1, "{task:?}");
    assert!(
        task[0].contains("D-FIXED-ROW-UNDECLARED: menu at row 9"),
        "{task:?}"
    );
    clean(&format!(
        "record F {{ name: text, hp: u8 }}\nvar foes: F[2] = [F(name: \"A\", hp: 1), F(name: \"B\", hp: 1)]\n{}",
        scene("  hud top 1\n", "  let t = await menu targets foes\n")
    ));
}

// ---- say -------------------------------------------------------------------

/// A say types into the message box's rows, which are declared.
#[test]
fn a_say_in_a_box_beside_a_top_hud_is_clean() {
    clean(&scene(
        "  hud top 1\n  messages rows 4 at row 14\n",
        "  await say \"HELLO\"\n",
    ));
}

// ---- no fixed layer (leaf o3jjsG) ----------------------------------------

/// A scene with no fixed layer declares no rows: a text written `on fixed`
/// there never shows, and its constant row is refused.
#[test]
fn a_text_on_fixed_in_a_scene_with_no_fixed_layer_is_refused() {
    let src = scene("", "  text \"X\" at (0, 3) on fixed\n");
    assert_eq!(
        all(&src),
        [
            "t.ldh:3:19 D-FIXED-ROW-UNDECLARED: text at row 3 is on the fixed layer, outside the rows scene S declares (none: it has no hud or messages), so it never shows"
        ]
    );
    assert_eq!(
        remedy(&src).as_deref(),
        Some("draw the text on bg, or give the scene a hud or messages that holds row 3")
    );
}

/// With no declared rows, a text on fixed never shows at any row, so one
/// at a row known only at run time is refused too, at its row, which the
/// message names as written (rulings ▸ Ninety-second round 6; leaf
/// sxXUCw). Until then it was left to the debug check.
#[test]
fn a_text_on_fixed_at_a_run_time_row_with_no_fixed_layer_is_refused() {
    let src = scene("  r: u8 = 3\n", "  text \"X\" at (0, r) on fixed\n");
    assert_eq!(
        all(&src),
        [
            "t.ldh:4:19 D-FIXED-ROW-UNDECLARED: text at row r is on the fixed layer, outside the rows scene S declares (none: it has no hud or messages), so it never shows"
        ]
    );
    assert_eq!(
        remedy(&src).as_deref(),
        Some("draw the text on bg, or give the scene a hud or messages that holds row r")
    );
}

/// The scene's handlers and nested blocks are its own bodies too.
#[test]
fn a_text_on_fixed_at_a_run_time_row_in_a_handler_or_block_with_no_fixed_layer_is_refused() {
    let src = "var r: u8 = 3\nscene S {\n  on press a {\n    text \"X\" at (0, r + 1) on fixed\n  }\n  if r > 1 {\n    text \"Y\" at (0, r) on fixed\n  }\n  wait 1\n}\nstart S\n";
    let got = all(src);
    assert_eq!(got.len(), 2, "{got:?}");
    assert!(
        got[0].contains("text at row r + 1 is on the fixed layer"),
        "{got:?}"
    );
    assert!(
        got[1].contains("text at row r is on the fixed layer"),
        "{got:?}"
    );
}

/// A text at a run-time row on bg, or by default (the background, with no
/// fixed layer), is never judged; and a scene with a fixed layer leaves a
/// run-time row to the debug check. A proc's text `on fixed` is judged by
/// the scene that calls it, which here declares no rows (leaf `WnX6Em`,
/// fixed_row_reach.rs): this test held it clean while a proc knew no scene.
#[test]
fn a_run_time_row_the_checker_cannot_judge_stays_clean() {
    let proc = all(
        "var r: u8 = 3\nproc banner(row: u8) { text \"P\" at (0, row) on fixed }\nscene S {\n  banner(r)\n  wait 1\n}\nstart S\n",
    );
    assert_eq!(proc.len(), 1, "{proc:?}");
    assert!(
        proc[0].contains("D-FIXED-ROW-UNDECLARED: text at row row"),
        "{proc:?}"
    );
    clean(
        "var r: u8 = 3\nproc banner(row: u8) { text \"P\" at (0, row) on fixed }\nscene S {\n  hud bottom 2\n  banner(r)\n  wait 1\n}\nstart S\n",
    );
    clean(&scene("  r: u8 = 3\n", "  text \"X\" at (0, r) on bg\n"));
    clean(&scene("  r: u8 = 3\n", "  text \"X\" at (0, r)\n"));
    clean(&scene(
        "  hud bottom 2\n  r: u8 = 3\n",
        "  text \"X\" at (0, r) on fixed\n",
    ));
}

// ---- a text running on (leaf o3jjsG) -------------------------------------

/// A text runs on from the map's last column into the next row (question
/// 451 (c)), so it is judged at every row it reaches: its first glyph on an
/// undeclared row is refused, at the text.
#[test]
fn a_text_running_on_into_an_undeclared_row_is_refused() {
    let src = scene("  hud top 2\n", "  text \"ABCDEFGH\" at (28, 1)\n");
    assert_eq!(
        all(&src),
        [
            "t.ldh:4:8 D-FIXED-ROW-UNDECLARED: glyph 5 of the text at row 2 is on the fixed layer, outside the rows scene S declares (rows 0 to 1), so it never shows"
        ]
    );
    assert_eq!(
        remedy(&src).as_deref(),
        Some("declare row 2 in the HUD's overlay, hud top 2 overlay 2, or draw the text on bg")
    );
}

/// Past a bottom HUD's last row, the remedy shortens or moves the text.
#[test]
fn a_text_running_on_past_a_bottom_hud_is_refused() {
    let src = scene("  hud bottom 2\n", "  text \"ABCDEFGH\" at (28, 17)\n");
    let got = all(&src);
    assert_eq!(got.len(), 1, "{got:?}");
    assert!(
        got[0].contains("glyph 5 of the text at row 18 is on the fixed layer"),
        "{got:?}"
    );
    assert_eq!(
        remedy(&src).as_deref(),
        Some("shorten it, or move it left, to end in row 17, or draw the text on bg")
    );
}

/// Running on into a declared row is clean.
#[test]
fn a_text_running_on_into_a_declared_row_is_clean() {
    clean(&scene(
        "  hud bottom 2\n",
        "  text \"ABCDEFGH\" at (28, 16)\n",
    ));
}
