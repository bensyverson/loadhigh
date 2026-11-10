//! Leaf gXo9PK (1): a statement written as a match arm's body is named
//! for what it is, once per arm, not as a reserved word to rename.

fn errors(src: &str) -> Vec<String> {
    ldh_syntax::check("t.ldh", src)
        .errors()
        .iter()
        .map(|d| format!("{}: {}", d.code.name(), d.message))
        .collect()
}

fn arms(body: &str) -> String {
    format!("enum Look {{ bare, wide }}\nfn f(l: Look) -> bool {{\n  match l {{\n{body}  }}\n}}\n")
}

#[test]
fn a_return_as_an_arms_body_is_a_statement_in_an_arm_once() {
    let es = errors(&arms(
        "    .bare => return false\n    .wide => { return true }\n",
    ));
    assert_eq!(es.len(), 1, "{es:?}");
    assert!(
        es[0].starts_with("D-STATEMENT-IN-ARM: return starts a statement"),
        "{es:?}"
    );
}

#[test]
fn each_arm_whose_body_is_a_statement_is_reported_once() {
    let es = errors(&arms(
        "    .bare => return false\n    .wide => return true\n",
    ));
    assert_eq!(es.len(), 2, "{es:?}");
    assert!(
        es.iter().all(|e| e.starts_with("D-STATEMENT-IN-ARM")),
        "{es:?}"
    );
}

#[test]
fn the_remedy_writes_the_statement_in_a_block() {
    let p = ldh_syntax::check(
        "t.ldh",
        &arms("    .bare => break\n    .wide => { return true }\n"),
    );
    let d = &p.errors()[0];
    assert_eq!(d.code.name(), "D-STATEMENT-IN-ARM");
    assert_eq!(
        d.remedy.as_deref(),
        Some("write the statement in a block: { break … }")
    );
}

#[test]
fn a_block_or_an_expression_as_an_arms_body_is_clean() {
    let es = errors(&arms("    .bare => { return false }\n    .wide => true\n"));
    assert!(es.is_empty(), "{es:?}");
}

#[test]
fn a_reserved_word_as_a_name_is_still_a_reserved_name() {
    let es = errors("proc p() {\n  var return = 1\n}\n");
    assert!(
        es.iter().any(|e| e.starts_with("D-RESERVED-NAME")),
        "{es:?}"
    );
}

// ---- A statement word in an if standing as an arm's body ------------------
// The builder's choice awaiting Ben (open question 114, option b): the
// recovery covers a statement-only word written as a branch's value of an
// if expression that is an arm's whole body, and the remedy makes the arm
// a block. ldh_grammar_check agrees (test_ldh_grammar_arm_statement.py).

fn looped(body: &str) -> String {
    format!(
        "proc p(x: u8, y: u8) {{\n  loop {{\n    match x {{\n{body}      _ => {{}}\n    }}\n  }}\n}}\n"
    )
}

/// The first error as `line:col CODE: message`, its remedy, and how many.
fn first_of(src: &str) -> (String, String, usize) {
    let p = ldh_syntax::check("t.ldh", src);
    let es = p.errors();
    let d = es.first().unwrap_or_else(|| panic!("accepted:\n{src}"));
    (
        format!(
            "{}:{} {}: {}",
            d.primary.line,
            d.primary.col,
            d.code.name(),
            d.message
        ),
        d.remedy.clone().unwrap_or_default(),
        es.len(),
    )
}

const IF_ARM: &str = "starts a statement; an if standing as a match arm's body is an expression, and its branches are values";

#[test]
fn a_break_in_an_if_as_an_arms_body_is_a_statement_in_an_arm() {
    let (d, remedy, n) = first_of(&looped("      2 => if y > 1 { break }\n"));
    assert_eq!(d, format!("4:23 D-STATEMENT-IN-ARM: break {IF_ARM}"));
    assert_eq!(remedy, "make the arm a block: => { if … { break … } }");
    assert_eq!(n, 1);
}

#[test]
fn a_statement_in_an_else_branch_or_an_else_if_is_one_too() {
    let (d, _, n) = first_of(&looped("      2 => if y > 1 { 1 } else { return }\n"));
    assert_eq!(d, format!("4:34 D-STATEMENT-IN-ARM: return {IF_ARM}"));
    assert_eq!(n, 1);
    let (d, _, n) = first_of(&looped(
        "      2 => if y > 1 { 1 } else if y > 2 { break } else { 2 }\n",
    ));
    assert_eq!(d, format!("4:43 D-STATEMENT-IN-ARM: break {IF_ARM}"));
    assert_eq!(n, 1);
}

#[test]
fn a_statement_on_the_next_line_of_the_branch_is_one_too() {
    let (d, _, n) = first_of(&looped("      2 => if y > 1 {\n        break\n      }\n"));
    assert_eq!(d, format!("5:9 D-STATEMENT-IN-ARM: break {IF_ARM}"));
    assert_eq!(n, 1);
}

#[test]
fn the_arms_after_it_parse_and_each_such_arm_reports_once() {
    let (_, _, n) = first_of(&looped(
        "      2 => if y > 1 { break }\n      3 => if y > 1 { 1 } else { continue }\n      4 => {}\n",
    ));
    assert_eq!(n, 2);
}

#[test]
fn an_if_with_values_as_an_arms_body_or_an_if_statement_in_a_block_is_clean() {
    for body in [
        "      2 => if y > 1 { 1 } else { 2 }\n",
        "      2 => { if y > 1 { break } }\n",
        "      2 => {\n        if y > 1 {\n          break\n        }\n      }\n",
    ] {
        let es = errors(&looped(body));
        assert!(es.is_empty(), "{es:?}\n{body}");
    }
}

#[test]
fn a_statement_in_an_if_that_is_not_the_arms_whole_body_is_still_a_reserved_name() {
    for body in [
        "      2 => f(if y > 1 { break } else { 1 })\n",
        "      2 => if y > 1 { if y > 2 { break } else { 1 } } else { 2 }\n",
    ] {
        let es = errors(&looped(body));
        assert!(
            es.first().is_some_and(|e| e.starts_with("D-RESERVED-NAME")),
            "{es:?}\n{body}"
        );
    }
    let es = errors("proc p() {\n  let v = if true { break } else { 1 }\n}\n");
    assert!(
        es.first().is_some_and(|e| e.starts_with("D-RESERVED-NAME")),
        "{es:?}"
    );
}
