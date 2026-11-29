//! A `dialog`'s `choice` is a list of texts (rulings ▸ Eighty-seventh
//! round 3; question 498): a list literal's items each `Exactly(text)`,
//! any other value of a list-of-texts type, and anything else
//! D-TYPE-MISMATCH. A choice's items are shown text, so a hole in one may
//! compute (rulings ▸ Eighty-seventh round 4).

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

/// The diagnostics of a scene whose one statement is `let c = await
/// dialog "Key?" choice <choice>`, after `decls`.
fn of(decls: &str, choice: &str) -> Vec<String> {
    all(&format!(
        "{decls}scene S {{\n  messages rows 4 at row 14\n  let c = await dialog \"Key?\" choice {choice}\n  wait 1\n}}\nstart S\n"
    ))
}

#[track_caller]
fn clean(decls: &str, choice: &str) {
    assert_eq!(of(decls, choice), Vec::<String>::new(), "{choice}");
}

#[track_caller]
fn mismatch(decls: &str, choice: &str, want: &str) {
    let got = of(decls, choice);
    assert!(!got.is_empty(), "{choice}");
    for d in &got {
        assert!(d.contains("D-TYPE-MISMATCH"), "{got:?}");
        assert!(d.contains(want), "want {want:?} in {got:?}");
    }
}

#[test]
fn a_list_of_texts_is_clean() {
    clean("", "[\"YES\", \"NO\"]");
}

#[test]
fn a_list_of_templates_with_computed_holes_is_clean() {
    let got = of("var n: u8 = 1\n", "[\"A{n + 1}\", \"NO\"]");
    // The hole's width is unknown, so W-CHOICE-WIDTH stands; the list is
    // typed as two texts, no error.
    assert!(got.iter().all(|d| d.contains("W-CHOICE-WIDTH")), "{got:#?}");
}

#[test]
fn a_named_list_of_texts_is_clean() {
    clean("let opts = [\"YES\", \"NO\"]\n", "opts");
    clean("let opts: text[2] = [\"YES\", \"NO\"]\n", "opts");
}

#[test]
fn a_list_of_numbers_is_a_type_mismatch_at_its_item() {
    mismatch("", "[1, 2]", "expected text");
}

#[test]
fn a_list_of_bools_is_a_type_mismatch() {
    mismatch("", "[true, false]", "expected text");
}

#[test]
fn a_list_mixing_a_text_and_a_number_names_the_number() {
    let got = of("", "[\"YES\", 2]");
    assert_eq!(got.len(), 1, "{got:?}");
    assert!(got[0].starts_with("3:46 D-TYPE-MISMATCH"), "{got:?}");
}

#[test]
fn a_number_is_a_type_mismatch() {
    mismatch(
        "",
        "5",
        "expected a list of texts in argument choice of dialog",
    );
}

#[test]
fn a_named_list_of_numbers_is_a_type_mismatch() {
    mismatch(
        "let opts: u8[2] = [1, 2]\n",
        "opts",
        "expected a list of texts in argument choice of dialog, found u8[2]",
    );
}

#[test]
fn an_array_rule_of_texts_is_clean() {
    clean("", "[for i in 0..2: \"X\"]");
}

/// The refusal stands beside an unrelated error a CST pass reports
/// (gotchas ▸ An elaborator diagnostic of a code no judge owns).
#[test]
fn the_refusal_stands_beside_another_error() {
    let got = all(
        "scene S {\n  messages rows 4 at row 14\n  let c = await dialog \"Key?\" choice 5\n  wait 1\n}\nproc p() {\n  wait 1\n}\nstart S\n",
    );
    assert!(got.iter().any(|d| d.contains("D-TYPE-MISMATCH")), "{got:?}");
    assert!(got.len() >= 2, "{got:?}");
}
