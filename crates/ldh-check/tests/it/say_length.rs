//! D-TEXT-TOO-LONG (rulings ▸ Ninety-fourth round 1, question 604 (a)):
//! one length limit for every rendered text. A `say`'s or `dialog`'s text
//! pages through the box, so the map's cells do not bound it as they bound
//! a `text … at`; it is held to the limit question 603 (a) sets for a text
//! place's glyph buffer instead, the hardware map's cells (1,024 on
//! `dmg`). The checker refuses a literal or a known-width template past
//! it; the rest is the interpreter's debug check `text_too_long`.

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
    let src = scene("", &format!("  await say \"{}\"\n", xs(1025)));
    assert_eq!(
        all(&src),
        [
            "t.ldh:3:13 D-TEXT-TOO-LONG: say shows a text of 1025 glyphs; a shown text holds at most 1024, the dmg tile map's cells"
        ]
    );
    assert_eq!(
        remedy(&src).as_deref(),
        Some("shorten the text, or split it across two says")
    );
}

#[test]
fn a_dialog_of_a_literal_past_the_limit_is_refused() {
    let src = scene("", &format!("  await dialog \"{}\"\n", xs(2000)));
    assert_eq!(
        all(&src),
        [
            "t.ldh:3:16 D-TEXT-TOO-LONG: dialog shows a text of 2000 glyphs; a shown text holds at most 1024, the dmg tile map's cells"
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
            xs(1100)
        ),
    );
    let got = all(&src);
    assert_eq!(got.len(), 1, "{got:?}");
    assert!(
        got[0].contains("D-TEXT-TOO-LONG: dialog shows a text of 1100 glyphs"),
        "{got:?}"
    );
}

/// A template whose every hole has a width no value passes is known wide:
/// `{n:1100}` on a `u8` shows 1,100 glyphs.
#[test]
fn a_say_of_a_known_width_template_past_the_limit_is_refused() {
    let src = scene("var n: u8 = 1\n", "  await say \"A{n:1100}\"\n");
    assert_eq!(
        all(&src),
        [
            "t.ldh:4:13 D-TEXT-TOO-LONG: say shows a text of 1101 glyphs; a shown text holds at most 1024, the dmg tile map's cells"
        ]
    );
}

#[test]
fn a_say_of_exactly_the_limit_checks_clean() {
    let src = scene("", &format!("  await say \"{}\"\n", xs(1024)));
    assert_eq!(all(&src), Vec::<String>::new());
}

/// A glyph is counted as shown: `\"` is one glyph, so 1,024 glyphs
/// written as 1,026 characters fit.
#[test]
fn a_say_counts_glyphs_not_characters() {
    let src = scene("", &format!("  await say \"{}\\\"\"\n", xs(1023)));
    assert_eq!(all(&src), Vec::<String>::new());
}

/// A hole of unknown width (a text, an unformatted number) leaves the
/// length to the run.
#[test]
fn a_say_of_a_template_of_unknown_width_checks_clean() {
    let src = scene(
        "var t: text\nvar n: u8 = 1\n",
        &format!("  await say \"{}{{t}}{{n}}\"\n", xs(1000)),
    );
    assert_eq!(all(&src), Vec::<String>::new());
}

/// A `say` in a task is judged as in a scene.
#[test]
fn a_say_past_the_limit_in_a_task_is_refused() {
    let src = format!(
        "task talk() {{\n  await say \"{}\"\n}}\nscene S {{\n  messages rows 2 at row 14\n  await talk()\n}}\nstart S\n",
        xs(1030)
    );
    let got = all(&src);
    assert_eq!(got.len(), 1, "{got:?}");
    assert!(
        got[0].starts_with("t.ldh:2:13 D-TEXT-TOO-LONG: say shows a text of 1030 glyphs"),
        "{got:?}"
    );
}

/// The refusal stands beside another error at the same statement, an
/// unknown name in the speed (owners.rs ▸ merge keeps an elaborator code
/// only where it owns it).
#[test]
fn the_refusal_stands_beside_another_error() {
    let src = scene("", &format!("  await say \"{}\" speed nope\n", xs(1025)));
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
