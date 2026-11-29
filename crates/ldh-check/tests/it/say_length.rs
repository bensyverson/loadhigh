//! D-TEXT-TOO-LONG (rulings ▸ Ninety-fourth round 1, question 604 (a);
//! Hundred-sixteenth round 1, question 920 (a)). A `say`'s or `dialog`'s
//! text pages through the box, so the map's cells do not bound it as they
//! bound a `text … at`; it is held to 128 glyphs, the limit for a text
//! drawn whole (question 862 (b)), which the ROM's buffer holds. It was
//! the hardware map's cells (1,024 on `dmg`, question 603 (a)) until
//! question 920 (a), and each length below moved with it. The checker
//! refuses a literal or a known-width template past it; the rest is the
//! interpreter's debug check `text_too_long`.

use super::rv101_probes::{all, diags_files};

/// A scene with a message box whose body is `body`, beside `globals`.
fn scene(globals: &str, body: &str) -> String {
    format!("{globals}scene S {{\n  messages rows 2 at row 14\n{body}  wait 9\n}}\nstart S\n")
}

fn xs(n: usize) -> String {
    "x".repeat(n)
}

fn remedy(src: &str) -> Option<String> {
    diags_files(&[("t.ldh", src)])
        .iter()
        .find(|d| d.code.name() == "D-TEXT-TOO-LONG")
        .and_then(|d| d.remedy.clone())
}

#[test]
fn a_say_of_a_literal_one_glyph_past_the_limit_is_refused() {
    let src = scene("", &format!("  await say \"{}\"\n", xs(129)));
    assert_eq!(
        all(&src),
        [
            "t.ldh:3:13 D-TEXT-TOO-LONG: say shows a text of 129 glyphs; a say or dialog shows at most 128"
        ]
    );
    assert_eq!(
        remedy(&src).as_deref(),
        Some("shorten the text, or split it across two says")
    );
}

#[test]
fn a_dialog_of_a_literal_past_the_limit_is_refused() {
    let src = scene("", &format!("  await dialog \"{}\"\n", xs(200)));
    assert_eq!(
        all(&src),
        [
            "t.ldh:3:16 D-TEXT-TOO-LONG: dialog shows a text of 200 glyphs; a say or dialog shows at most 128"
        ]
    );
    assert_eq!(
        remedy(&src).as_deref(),
        Some("shorten the text, or split it across two dialogs")
    );
}

/// A dialog with a choice is judged by its text alone.
#[test]
fn a_dialog_with_a_choice_past_the_limit_is_refused() {
    let src = scene(
        "",
        &format!(
            "  let c = await dialog \"{}\" choice [\"A\", \"B\"]\n",
            xs(130)
        ),
    );
    let got = all(&src);
    assert_eq!(got.len(), 1, "{got:?}");
    assert!(
        got[0].contains("D-TEXT-TOO-LONG: dialog shows a text of 130 glyphs"),
        "{got:?}"
    );
}

/// A template whose every hole has a width no value passes is known wide:
/// `{n:200}` on a `u8` shows 200 glyphs.
#[test]
fn a_say_of_a_known_width_template_past_the_limit_is_refused() {
    let src = scene("var n: u8 = 1\n", "  await say \"A{n:200}\"\n");
    assert_eq!(
        all(&src),
        [
            "t.ldh:4:13 D-TEXT-TOO-LONG: say shows a text of 201 glyphs; a say or dialog shows at most 128"
        ]
    );
}

#[test]
fn a_say_of_exactly_the_limit_checks_clean() {
    let src = scene("", &format!("  await say \"{}\"\n", xs(128)));
    assert_eq!(unwrapped(&src), Vec::<String>::new());
}

/// A glyph is counted as shown: `\"` is one glyph, so 128 glyphs
/// written as 129 characters fit.
#[test]
fn a_say_counts_glyphs_not_characters() {
    let src = scene("", &format!("  await say \"{}\\\"\"\n", xs(127)));
    assert_eq!(unwrapped(&src), Vec::<String>::new());
}

/// The diagnostics of `src` less W-TEXT-WRAPS: a text at this limit wraps
/// in the box, which W-TEXT-WRAPS warns of, and the limit is this file's.
fn unwrapped(src: &str) -> Vec<String> {
    all(src)
        .into_iter()
        .filter(|d| !d.contains("W-TEXT-WRAPS"))
        .collect()
}

/// A hole of unknown width (a text, an unformatted number) leaves the
/// length to the run.
#[test]
fn a_say_of_a_template_of_unknown_width_checks_clean() {
    let src = scene(
        "var t: text\nvar n: u8 = 1\n",
        &format!("  await say \"{}{{t}}{{n}}\"\n", xs(120)),
    );
    assert_eq!(all(&src), Vec::<String>::new());
}

/// A `say` in a task is judged as in a scene.
#[test]
fn a_say_past_the_limit_in_a_task_is_refused() {
    let src = format!(
        "task talk() {{\n  await say \"{}\"\n}}\nscene S {{\n  messages rows 2 at row 14\n  await talk()\n}}\nstart S\n",
        xs(130)
    );
    let got = all(&src);
    assert_eq!(got.len(), 1, "{got:?}");
    assert!(
        got[0].starts_with("t.ldh:2:13 D-TEXT-TOO-LONG: say shows a text of 130 glyphs"),
        "{got:?}"
    );
}

/// The refusal stands beside another error at the same statement, an
/// unknown name in the speed (owners.rs ▸ merge keeps an elaborator code
/// only where it owns it).
#[test]
fn the_refusal_stands_beside_another_error() {
    let src = scene("", &format!("  await say \"{}\" speed nope\n", xs(129)));
    let got = all(&src);
    assert!(got.iter().any(|d| d.contains("D-TEXT-TOO-LONG")), "{got:?}");
    assert!(got.iter().any(|d| d.contains("D-UNKNOWN-NAME")), "{got:?}");
    assert_eq!(
        got.iter().filter(|d| d.contains("D-TEXT-TOO-LONG")).count(),
        1,
        "{got:?}"
    );
}

/// A menu item and a `text … at` keep their own bound, the map's cells
/// from their cell (D-TEXT-OUTSIDE-MAP), not this code.
#[test]
fn a_text_at_past_the_limit_keeps_its_own_code() {
    let src = scene("", &format!("  text \"{}\" at (0, 0)\n", xs(1025)));
    let got = all(&src);
    assert!(
        got.iter().all(|d| !d.contains("D-TEXT-TOO-LONG")),
        "{got:?}"
    );
    assert!(
        got.iter().any(|d| d.contains("D-TEXT-OUTSIDE-MAP")),
        "{got:?}"
    );
}

/// A say of the map's cells, 1,024 glyphs, the old limit, is refused now.
#[test]
fn a_say_of_the_maps_cells_is_refused() {
    let src = scene("", &format!("  await say \"{}\"\n", xs(1024)));
    assert_eq!(
        all(&src),
        [
            "t.ldh:3:13 D-TEXT-TOO-LONG: say shows a text of 1024 glyphs; a say or dialog shows at most 128"
        ]
    );
}
