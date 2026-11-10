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
