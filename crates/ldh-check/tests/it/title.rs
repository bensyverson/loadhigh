//! `game { title: "…" }`, the cartridge header's title (06 ▸ Banking ▸ The
//! header's title): at most 15 characters of printable ASCII, written as
//! written, else D-TITLE; without one the title is the `game` name
//! uppercased, cut at 15.

const BODY: &str = "scene S {\n  wait 1\n}\nstart S\n";

fn source(settings: &str) -> String {
    format!("game PocketAdventures {{ target: dmg, edition: 1{settings} }}\n{BODY}")
}

/// The diagnostics as `CODE: message @col`.
fn diagnostics(src: &str) -> Vec<String> {
    let parses = [ldh_syntax::check("t.ldh", src)];
    assert!(parses[0].errors().is_empty(), "{src}");
    ldh_check::check(&parses)
        .diagnostics
        .iter()
        .map(|d| format!("{}: {} @{}", d.code.name(), d.message, d.primary.col))
        .collect()
}

fn header_title(src: &str) -> String {
    let parses = [ldh_syntax::check("t.ldh", src)];
    let checked = ldh_check::check(&parses);
    let typed = checked
        .runnable()
        .unwrap_or_else(|| panic!("{src}: {:?}", checked.diagnostics));
    typed.game.as_ref().expect("a manifest").header_title()
}

#[test]
fn a_title_of_printable_ascii_is_written_as_written() {
    for (written, title) in [
        (r#""Pocket Quest!""#, "Pocket Quest!"),
        (r#""123456789012345""#, "123456789012345"),
        (r#""a \"b\" \\ \{c\}""#, r#"a "b" \ {c}"#),
        (r#""~ lower ~""#, "~ lower ~"),
        (r#""""#, ""),
    ] {
        let src = source(&format!(", title: {written}"));
        assert_eq!(diagnostics(&src), Vec::<String>::new(), "{written}");
        assert_eq!(header_title(&src), title, "{written}");
    }
}

#[test]
fn without_a_title_the_name_is_uppercased_and_cut_at_15() {
    assert_eq!(header_title(&source("")), "POCKETADVENTURE");
    let short = format!("game My_2nd {{ target: dmg, edition: 1 }}\n{BODY}");
    assert_eq!(header_title(&short), "MY_2ND");
}

/// The column of the value in `source`'s first line.
const AT: usize = 57;

#[test]
fn a_title_past_15_characters_is_refused_never_cut() {
    assert_eq!(
        diagnostics(&source(r#", title: "1234567890123456""#)),
        [format!(
            "D-TITLE: title: \"1234567890123456\" is 16 characters; the cartridge header holds 15 @{AT}"
        )]
    );
}

#[test]
fn a_title_holds_printable_ascii_only() {
    for (written, named) in [
        (r#""Café""#, "é"),
        (r#""ポン""#, "ポ"),
        (r#""a\nb""#, r"\n"),
        (r#""a\g{heart}""#, r"\g{heart}"),
    ] {
        assert_eq!(
            diagnostics(&source(&format!(", title: {written}"))),
            [format!(
                "D-TITLE: title: {written} holds {named}, which is not printable ASCII @{AT}"
            )],
            "{written}"
        );
    }
}

#[test]
fn a_title_is_one_string_literal() {
    for written in ["PONG", "7", r#"("PONG")"#, r#""A{1}""#, r#""A" + "B""#] {
        assert_eq!(
            diagnostics(&source(&format!(", title: {written}"))),
            [format!(
                "D-TITLE: title: {written} is not a string in quotes @{AT}"
            )],
            "{written}"
        );
    }
}

#[test]
fn a_second_title_is_the_setting_twice_error_every_setting_has() {
    let found = diagnostics(&source(r#", title: "A", title: "B""#));
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].starts_with("D-MEMBER-TWICE: "), "{found:?}");
}

/// The printed typed AST keeps the setting.
#[test]
fn the_typed_ast_prints_the_title() {
    let parses = [ldh_syntax::check("t.ldh", &source(r#", title: "A \"B\"""#))];
    let checked = ldh_check::check(&parses);
    let printed = ldh_ir::ast::Printer::new(checked.runnable().unwrap()).program();
    assert!(printed.contains(r#"title: "A \"B\"""#), "{printed}");
}
