//! `\{` and `\}` are a literal brace (rulings ▸ Forty-third round 7; 02 ▸
//! Literals): text the checker never reads as a hole, beside a hole that
//! it still checks.

fn codes(src: &str) -> Vec<String> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    let parses = [parse];
    ldh_check::check(&parses)
        .diagnostics
        .iter()
        .map(|d| format!("{} :{}:{}", d.code.name(), d.primary.line, d.primary.col))
        .collect()
}

fn show(template: &str) -> String {
    format!("proc show() {{\n  text \"{template}\" at (0, 0)\n}}\n")
}

#[test]
fn escaped_braces_around_a_name_are_text() {
    assert_eq!(codes(&show(r"\{nosuch\}")), Vec::<String>::new());
    assert_eq!(codes(&show(r"\{nosuch:3\}")), Vec::<String>::new());
}

#[test]
fn a_hole_beside_escaped_braces_is_still_checked() {
    // `  text "\{ {nosuch} \}"`: the hole's name starts at column 13.
    assert_eq!(codes(&show(r"\{ {nosuch} \}")), ["D-UNKNOWN-NAME :2:13"]);
}

#[test]
fn escaped_braces_in_a_top_level_let_are_text() {
    assert_eq!(codes("let T = \"\\{nosuch\\}\"\n"), Vec::<String>::new());
}
