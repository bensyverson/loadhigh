//! Rulings ▸ Eighty-ninth round 1 (question 570 (c)): a top HUD's second
//! window segment is declared on its `hud` setting, `hud top 1 overlay 9`
//! or `overlay 9..11`. D-HUD-OVERLAY refuses an overlay on a bottom HUD,
//! one that overlaps a declared fixed row, runs past the screen or holds
//! no row, and a second one; D-FIXED-ROW-UNDECLARED (once D-TEXT-BELOW-HUD)
//! refuses a text on the fixed layer (written `on fixed`, or by default) at
//! a constant row below a top HUD outside every declared row, in the
//! scene's own script and handlers (fixed_rows.rs holds the other scenes
//! and the menu).
//! What the checker cannot see, a text in a proc, task or actor or at a
//! row known at run time, is the interpreter's debug check.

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

// ---- D-HUD-OVERLAY ---------------------------------------------------------

#[test]
fn an_overlay_below_a_top_hud_is_clean() {
    clean(&scene("  hud top 1 overlay 9\n", ""));
    clean(&scene("  hud top 2 overlay 2..18\n", ""));
    clean(&scene("  hud top 1 overlay 17\n", ""));
}

#[test]
fn an_overlay_over_the_huds_rows_is_refused() {
    assert_eq!(
        all(&scene("  hud top 1 overlay 0\n", "")),
        ["t.ldh:2:13 D-HUD-OVERLAY: overlay 0 overlaps hud top 1's rows"]
    );
    assert_eq!(
        all(&scene("  hud top 2 overlay 1..3\n", "")),
        ["t.ldh:2:13 D-HUD-OVERLAY: overlay 1..3 overlaps hud top 2's rows"]
    );
    assert_eq!(
        remedy(&scene("  hud top 1 overlay 0\n", "")).as_deref(),
        Some(
            "declare one overlay on a top HUD, of rows below it and on the screen: hud top 1 overlay 9"
        )
    );
}

#[test]
fn an_overlay_over_the_message_box_is_refused() {
    assert_eq!(
        all(&scene(
            "  hud top 1 overlay 12..15\n  messages rows 4 at row 14\n",
            ""
        )),
        ["t.ldh:2:13 D-HUD-OVERLAY: overlay 12..15 overlaps the message box's rows"]
    );
}

#[test]
fn an_overlay_on_a_bottom_hud_is_refused() {
    assert_eq!(
        all(&scene("  hud bottom 2 overlay 9\n", "")),
        [
            "t.ldh:2:16 D-HUD-OVERLAY: overlay 9 is on hud bottom 2; only a top HUD has a second window segment"
        ]
    );
}

#[test]
fn an_overlay_past_the_screen_is_refused() {
    assert_eq!(
        all(&scene("  hud top 1 overlay 17..20\n", "")),
        ["t.ldh:2:13 D-HUD-OVERLAY: overlay 17..20 runs past the screen's last row, 17"]
    );
    assert_eq!(
        all(&scene("  hud top 1 overlay 18\n", "")),
        ["t.ldh:2:13 D-HUD-OVERLAY: overlay 18 runs past the screen's last row, 17"]
    );
}

#[test]
fn an_overlay_of_no_rows_is_refused() {
    for rows in ["9..9", "9..8"] {
        assert_eq!(
            all(&scene(&format!("  hud top 1 overlay {rows}\n"), "")),
            [format!(
                "t.ldh:2:13 D-HUD-OVERLAY: overlay {rows} holds no row"
            )]
        );
    }
}

#[test]
fn a_second_overlay_is_refused_on_one_line_or_two() {
    assert_eq!(
        all(&scene("  hud top 1 overlay 9 overlay 12\n", "")),
        ["t.ldh:2:23 D-HUD-OVERLAY: scene S declares a second overlay; the first is at :2"]
    );
    assert_eq!(
        all(&scene(
            "  hud top 1 overlay 9\n  hud top 1 overlay 12\n",
            ""
        )),
        ["t.ldh:3:13 D-HUD-OVERLAY: scene S declares a second overlay; the first is at :2"]
    );
}

/// In an actor the setting is refused as a scene setting, whole.
#[test]
fn an_overlay_in_an_actor_is_a_scene_setting_in_an_actor() {
    let src = "actor A 8x8 {\n  hud bottom 1 overlay 9\n  loop { yield }\n}\n";
    let p = ldh_syntax::check("t.ldh", src);
    let got: Vec<String> = p.errors().iter().map(|d| d.message.clone()).collect();
    assert_eq!(
        got,
        ["hud bottom 1 overlay 9 is a scene setting; actor A cannot declare it"]
    );
}

/// The refusal stands beside another pass's error (owners.rs ▸ merge).
#[test]
fn an_overlay_refusal_stands_beside_another_error() {
    let got = all(&scene(
        "  hud top 1 overlay 0\n  voices all\n  voices all\n",
        "",
    ));
    assert!(got.iter().any(|d| d.contains("D-HUD-OVERLAY")), "{got:?}");
    assert!(got.iter().any(|d| d.contains("D-SETTING-TWICE")), "{got:?}");
}

// ---- D-FIXED-ROW-UNDECLARED ------------------------------------------------

const BELOW: &str = "D-FIXED-ROW-UNDECLARED: text at row 9 is on the fixed layer, outside the rows scene S declares (row 0), so it never shows";

#[test]
fn a_text_on_fixed_below_a_top_hud_with_no_overlay_is_refused() {
    let src = scene("  hud top 1\n", "  text \"PAUSE\" at (7, 9) on fixed\n");
    assert_eq!(all(&src), [format!("t.ldh:4:23 {BELOW}")]);
    assert_eq!(
        remedy(&src).as_deref(),
        Some("declare row 9 in the HUD's overlay, hud top 1 overlay 9, or draw the text on bg")
    );
}

/// A text with no `on` goes to the fixed layer in a scene with a `hud`
/// (04 §7).
#[test]
fn a_default_layer_text_below_a_top_hud_is_refused() {
    let src = scene("  hud top 1\n", "  text \"PAUSE\" at (7, 9)\n");
    assert_eq!(all(&src), [format!("t.ldh:4:23 {BELOW}")]);
}

#[test]
fn a_text_on_bg_or_in_the_hud_is_clean() {
    clean(&scene(
        "  hud top 1\n",
        "  text \"PAUSE\" at (7, 9) on bg\n",
    ));
    clean(&scene(
        "  hud top 2\n",
        "  text \"SCORE\" at (0, 1) on fixed\n",
    ));
}

#[test]
fn a_text_in_the_declared_overlay_is_clean() {
    clean(&scene(
        "  hud top 1 overlay 9\n",
        "  text \"PAUSE\" at (7, 9) on fixed\n",
    ));
    clean(&scene(
        "  hud top 1 overlay 8..11\n",
        "  text \"PAUSE\" at (7, 10)\n",
    ));
}

#[test]
fn a_text_outside_the_declared_overlay_is_refused() {
    let src = scene("  hud top 1 overlay 8..11\n", "  text \"X\" at (7, 11)\n");
    assert_eq!(
        all(&src),
        [
            "t.ldh:4:19 D-FIXED-ROW-UNDECLARED: text at row 11 is on the fixed layer, outside the rows scene S declares (rows 0 and 8 to 10), so it never shows"
        ]
    );
}

/// The fixed layer has no rows past the screen to scroll into view.
#[test]
fn a_text_on_fixed_past_the_screen_is_refused() {
    let src = scene(
        "  hud top 1 overlay 9\n",
        "  text \"X\" at (0, 20) on fixed\n",
    );
    let got = all(&src);
    assert_eq!(got.len(), 1, "{got:?}");
    assert!(
        got[0].contains("D-FIXED-ROW-UNDECLARED: text at row 20"),
        "{got:?}"
    );
}

/// A row in the message box is a declared row.
#[test]
fn a_text_in_the_message_box_is_clean_and_one_between_is_refused() {
    let settings = "  hud top 1\n  messages rows 4 at row 14\n";
    clean(&scene(settings, "  text \"X\" at (0, 15) on fixed\n"));
    let got = all(&scene(settings, "  text \"X\" at (0, 9) on fixed\n"));
    assert_eq!(got.len(), 1, "{got:?}");
    assert!(got[0].contains("D-FIXED-ROW-UNDECLARED"), "{got:?}");
}

/// A top-level `let` the checker folds is a constant row.
#[test]
fn a_folded_constant_row_is_refused() {
    let src = format!(
        "let R: u8 = 9\n{}",
        scene("  hud top 1\n", "  text \"PAUSE\" at (7, R) on fixed\n")
    );
    let got = all(&src);
    assert_eq!(got, [format!("t.ldh:5:23 {BELOW}")]);
}

/// A handler's body and a nested block are the scene's own.
#[test]
fn a_text_in_a_handler_or_a_nested_block_is_refused() {
    let src = "scene S {\n  hud top 1\n  on press start {\n    if true {\n      text \"PAUSE\" at (7, 9) on fixed\n    }\n  }\n  wait 9\n}\nstart S\n";
    assert_eq!(all(src), [format!("t.ldh:5:27 {BELOW}")]);
}

/// A row known only at run time is no constant: the interpreter's debug
/// check. A proc's and an actor's text are judged by the scene that runs
/// them (leaf `WnX6Em`, fixed_row_reach.rs): this test held them clean
/// while the checker judged a scene's own bodies only.
#[test]
fn what_the_checker_cannot_see_is_left_to_the_debug_check() {
    for src in [
        "proc banner() { text \"PAUSE\" at (7, 9) on fixed }\nscene S {\n  hud top 1\n  banner()\n  wait 9\n}\nstart S\n",
        "actor A 8x8 {\n  text \"PAUSE\" at (7, 9) on fixed\n  loop { yield }\n}\nscene S {\n  hud top 1\n  spawn A\n  wait 9\n}\nstart S\n",
    ] {
        let got = all(src);
        assert_eq!(got.len(), 1, "{got:?}");
        assert!(got[0].contains(BELOW), "{got:?}");
    }
    clean(&scene(
        "  hud top 1\n  r: u8 = 9\n",
        "  text \"PAUSE\" at (7, r) on fixed\n",
    ));
}

/// A scene with no top HUD is judged too (rulings ▸ Ninety-second round
/// 6, question 579 (b)): until then it was not.
#[test]
fn a_scene_with_no_top_hud_is_judged() {
    let got = all(&scene(
        "  hud bottom 2\n",
        "  text \"X\" at (0, 3) on fixed\n",
    ));
    assert_eq!(got.len(), 1, "{got:?}");
    assert!(
        got[0].contains("D-FIXED-ROW-UNDECLARED: text at row 3"),
        "{got:?}"
    );
}

/// The refusal stands beside another pass's error (owners.rs ▸ merge).
#[test]
fn a_text_refusal_stands_beside_another_error() {
    let got = all(&scene(
        "  hud top 1\n  voices all\n  voices all\n",
        "  text \"PAUSE\" at (7, 9) on fixed\n",
    ));
    assert!(
        got.iter().any(|d| d.contains("D-FIXED-ROW-UNDECLARED")),
        "{got:?}"
    );
    assert!(got.iter().any(|d| d.contains("D-SETTING-TWICE")), "{got:?}");
}
