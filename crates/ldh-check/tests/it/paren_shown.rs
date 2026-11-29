//! A shown text in parentheses (`await say ("…")`, `text ("…") at …`, a
//! menu item `("…")`) is the text itself: it checks as the bare form does.
//! `await say ("{atk * 2}")` was D-CHECKER-GAP "a part of this program" at
//! 1:1 (found by leaf `pwSnlo`).

fn all(src: &str) -> Vec<String> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    ldh_check::check(&[parse])
        .diagnostics
        .iter()
        .map(|d| {
            format!(
                "{}:{} {}: {}",
                d.primary.line,
                d.primary.col,
                d.code.name(),
                d.message
            )
        })
        .collect()
}

fn clean(body: &str) {
    let src = format!("var atk: u8 = 3\nscene Main {{\n{body}}}\n");
    assert_eq!(all(&src), Vec::<String>::new(), "{src}");
}

#[test]
fn a_parenthesized_say_operand_checks_clean() {
    clean("  await say (\"{atk * 2}\")\n");
}

#[test]
fn a_parenthesized_plain_say_operand_checks_clean() {
    clean("  await say (\"hello\")\n");
}

#[test]
fn a_parenthesized_text_operand_checks_clean() {
    clean("  text (\"{atk + 1}\") at (1, 1)\n");
}

#[test]
fn a_parenthesized_menu_item_checks_clean() {
    // The scene has no message box, so the menu draws at 32 columns.
    clean("  let c = await menu [(\"A {atk}\"), \"B\"]\n");
}

#[test]
fn a_parenthesized_dialog_prompt_checks_clean() {
    clean("  let c = await dialog (\"Go {atk}?\") choice [\"YES\", \"NO\"]\n");
}

#[test]
fn a_doubly_parenthesized_say_operand_checks_clean() {
    clean("  await say ((\"{atk * 2}\"))\n");
}
