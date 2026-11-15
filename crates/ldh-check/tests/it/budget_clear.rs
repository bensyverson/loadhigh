//! D-WRITES-EXCEED-BUDGET sizes `clear(fixed)` and `clear(bg)` (rulings ▸
//! Eighty-eighth round 7 (c), question 520 (c)): the fixed layer's
//! declared rows, a `hud`'s, the message box's and a second window
//! segment's, each the screen's width (20 + E = 25), and the whole
//! hardware map, 32 rows of 32 + E. On the `dmg` profile, B = 170, H = 8.

fn diags(src: &str) -> Vec<(String, u32, u32, String)> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    let parses = [parse];
    ldh_check::check(&parses)
        .diagnostics
        .iter()
        .map(|d| {
            (
                d.code.name().to_owned(),
                d.primary.line,
                d.primary.col,
                d.message.clone(),
            )
        })
        .collect()
}

const CODE: &str = "D-WRITES-EXCEED-BUDGET";

#[track_caller]
fn over(src: &str, line: u32, col: u32) -> String {
    let got = diags(src);
    got.iter()
        .find(|(c, l, k, _)| c == CODE && *l == line && *k == col)
        .map(|d| d.3.clone())
        .unwrap_or_else(|| panic!("want {CODE} at {line}:{col}, got {got:?}"))
}

#[track_caller]
fn fits(src: &str) {
    let got = diags(src);
    assert!(
        !got.iter().any(|d| d.0 == CODE),
        "want no {CODE}, got {got:?}"
    );
}

fn scene(settings: &str, body: &str) -> String {
    format!("scene S {{\n{settings}  wait 1\n{body}  wait 1\n}}\nstart S\n")
}

/// The whole map in an ordinary tick is 32 × 32 + 32 × 5 + 8 = 1,192.
#[test]
fn clear_bg_after_the_first_tick_exceeds_the_budget() {
    let m = over(&scene("", "  clear(bg)\n"), 3, 3);
    assert_eq!(
        m,
        "clear bg writes 1024 bytes in 32 entries, 1024 + 32 × 5 + 8 = 1192 in one tick; the budget is 170 outside a cut"
    );
}

/// In the scene's first tick, inside a cut or opted in to tearing, the
/// whole map is not budgeted.
#[test]
fn clear_bg_behind_a_cut_or_allowed_to_tear_fits() {
    fits("scene S {\n  clear(bg)\n  wait 1\n}\nstart S\n");
    fits(&scene("", "  cut {\n    clear(bg)\n  }\n"));
    fits(&scene("", "  allow tear {\n    clear(bg)\n  }\n"));
    fits("scene S allow tear {\n  wait 1\n  clear(bg)\n  wait 1\n}\nstart S\n");
}

/// An actor's script knows no scene, and still clears the whole map.
#[test]
fn clear_bg_in_an_actors_script_exceeds_the_budget() {
    let src = "actor A 8x8 {\n  wait 1\n  clear(bg)\n  loop { yield }\n}\nscene S {\n  spawn A\n  wait 9\n}\nstart S\n";
    over(src, 3, 3);
}

/// The shmup's PAUSE: a one-row top HUD and its overlay row, `hud top 1
/// overlay 9`, 2 × 25 + 8.
#[test]
fn clear_fixed_under_a_top_hud_fits() {
    fits(&scene(
        "  hud top 1 overlay 9\n",
        "  text \"PAUSE\" at (7, 9) on fixed\n  wait 1\n  clear(fixed)\n",
    ));
}

/// A seven-row message box is 7 × 25 + 8 = 183.
#[test]
fn clear_fixed_of_a_seven_row_box_exceeds_the_budget() {
    let m = over(
        &scene("  messages rows 7 at row 11\n", "  clear(fixed)\n"),
        4,
        3,
    );
    assert_eq!(
        m,
        "clear fixed writes 140 bytes in 7 entries, 140 + 7 × 5 + 8 = 183 in one tick; the budget is 170 outside a cut"
    );
}

/// A box of six rows, 6 × 25 + 8 = 158, fits; a one-row top HUD and the
/// same box are seven rows, 183.
#[test]
fn a_hud_and_a_box_add_their_rows() {
    fits(&scene("  messages rows 6 at row 12\n", "  clear(fixed)\n"));
    let both = scene(
        "  hud top 1\n  messages rows 6 at row 12\n",
        "  clear(fixed)\n",
    );
    over(&both, 5, 3);
}

/// Each declared overlay row is a row of the top HUD's second window
/// segment, drawn on or not (rulings ▸ Eighty-ninth round 1, question
/// 570): six of them and the HUD are 7 × 25 + 8 = 183.
#[test]
fn each_overlay_row_below_a_top_hud_counts() {
    let src = scene("  hud top 1 overlay 3..9\n", "  clear(fixed)\n");
    over(&src, 4, 3);
    // Five overlay rows and the HUD, 158, fit.
    fits(&scene("  hud top 1 overlay 3..8\n", "  clear(fixed)\n"));
}

/// One overlay row, written without a range, is one row: 3 × 25 + 8 with
/// a two-row HUD.
#[test]
fn a_one_row_overlay_is_one_row() {
    fits(&scene("  hud top 2 overlay 9\n", "  clear(fixed)\n"));
    let m = over(
        &scene(
            "  hud top 2 overlay 9\n  messages rows 4 at row 14\n",
            "  clear(fixed)\n",
        ),
        5,
        3,
    );
    assert_eq!(
        m,
        "clear fixed writes 140 bytes in 7 entries, 140 + 7 × 5 + 8 = 183 in one tick; the budget is 170 outside a cut"
    );
}
