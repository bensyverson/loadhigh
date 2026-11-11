//! Rulings ▸ Forty-seventh round 8, 9 and 13, syntax side, as
//! scripts/test_ldh_grammar_forty_seventh.py pins them for the Python
//! checker: an `if`, `else if` or `guard` condition is a list of clauses
//! separated by commas, each `let b`, `let PATTERN = e` or a test; `guard
//! CLAUSES else { … }` is a statement and `guard` is reserved; no comma
//! trails the last clause. The views give each condition as typed clauses.

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::ast::{Clause, Stmt};
use ldh_syntax::{check, parse};

fn errors(src: &str) -> Vec<Diagnostic> {
    check("t.ldh", src).errors().to_vec()
}

/// `stmt` as the one statement of a proc: it starts at 2:3.
fn body(stmt: &str) -> String {
    format!("proc p() {{\n  {stmt}\n}}\n")
}

#[track_caller]
fn assert_parses(src: &str) {
    let errs = errors(src);
    let described: Vec<String> = errs
        .iter()
        .map(|d| format!("{}:{}: {}", d.primary.line, d.primary.col, d.message))
        .collect();
    assert!(errs.is_empty(), "{src:?}: {described:?}");
}

#[track_caller]
fn assert_error_at(src: &str, code: Code, at: (u32, u32)) {
    let errs = errors(src);
    assert!(!errs.is_empty(), "{src:?}: no error");
    let d = &errs[0];
    assert_eq!(d.code, code, "{src:?}: {d:#?}");
    assert_eq!((d.primary.line, d.primary.col), at, "{src:?}: {d:#?}");
}

/// Each clause as a short tag: `unwrap b`, `bind x = e`, `test e`.
fn tag(c: &Clause<'_>) -> String {
    match c {
        Clause::Unwrap(u) => format!("unwrap {}", u.name().map_or("?", |n| n.text)),
        Clause::Bind(b) => format!(
            "bind {} = {}",
            b.pattern()
                .map_or(String::new(), |p| p.0.text().trim().to_owned()),
            b.value()
                .map_or(String::new(), |e| e.syntax().text().trim().to_owned())
        ),
        Clause::Test(e) => format!("test {}", e.syntax().text().trim()),
    }
}

/// The first statement of the proc in `src`, handed to `f`.
fn first_stmt<R>(src: &str, f: impl FnOnce(Stmt<'_>) -> R) -> R {
    let p = parse("t.ldh", src);
    let file = p.file();
    let item = file.items().next().unwrap();
    let body = item.callable().unwrap().body().unwrap();
    let s = body.stmts().next().expect("a statement");
    f(s)
}

/// An `if` statement's branches as tags: one list per branch, empty for
/// the final `else`.
fn if_branches(src: &str) -> Vec<Vec<String>> {
    first_stmt(src, |s| match s {
        Stmt::If(i) => i
            .if_branches()
            .iter()
            .map(|b| b.clauses.iter().map(tag).collect())
            .collect(),
        Stmt::IfLet(i) => {
            let mut out = vec![i.clauses().iter().map(tag).collect::<Vec<_>>()];
            if i.else_block().is_some() {
                out.push(Vec::new());
            }
            out
        }
        _ => panic!("an if: {src:?}"),
    })
}

fn tags(want: &[&[&str]]) -> Vec<Vec<String>> {
    want.iter()
        .map(|b| b.iter().map(|s| (*s).to_owned()).collect())
        .collect()
}

// ---- if let b -------------------------------------------------------------

#[test]
fn if_let_unwraps_a_name_in_place() {
    let src = body("if let b { b.hp = 1 }");
    assert_parses(&src);
    assert_eq!(if_branches(&src), tags(&[&["unwrap b"]]));
}

#[test]
fn if_let_unwrap_takes_an_else() {
    let src = body("if let b { x = 1 } else { x = 2 }");
    assert_parses(&src);
    assert_eq!(if_branches(&src), tags(&[&["unwrap b"], &[]]));
}

#[test]
fn the_bind_form_keeps_its_own_node_and_views() {
    let src = body("if let s = b { x = 1 } else { x = 2 }");
    assert_parses(&src);
    first_stmt(&src, |s| {
        let Stmt::IfLet(i) = s else {
            panic!("an IfLet")
        };
        assert_eq!(i.pattern().unwrap().0.text().trim(), "s");
        assert_eq!(i.value().unwrap().syntax().text().trim(), "b");
        assert_eq!(i.then_block().unwrap().0.text().trim(), "{ x = 1 }");
        assert_eq!(i.else_block().unwrap().0.text().trim(), "{ x = 2 }");
    });
    assert_eq!(if_branches(&src), tags(&[&["bind s = b"], &[]]));
}

#[test]
fn the_bind_form_still_takes_a_spawn() {
    let src = body("if let k = spawn K in ks { x = 1 }");
    assert_parses(&src);
    assert_eq!(if_branches(&src), tags(&[&["bind k = spawn K in ks"]]));
}

#[test]
fn a_plain_if_keeps_its_shape() {
    let src = body("if a { x = 1 } else if b { x = 2 } else { x = 3 }");
    assert_parses(&src);
    first_stmt(&src, |s| {
        let Stmt::If(i) = s else { panic!("an If") };
        assert!(i.is_plain());
    });
    assert_eq!(if_branches(&src), tags(&[&["test a"], &["test b"], &[]]));
}

#[test]
fn an_unwrap_takes_a_name_not_a_path() {
    assert_error_at(&body("if let b.c { x = 1 }"), Code::Syntax, (2, 14));
}

#[test]
fn if_let_with_nothing_is_refused() {
    assert_error_at(&body("if let { x = 1 }"), Code::Syntax, (2, 10));
}

// ---- chains ---------------------------------------------------------------

#[test]
fn a_chain_mixes_the_three_clauses() {
    let src = body("if let b, b.hp < 3, let target = nearest(b) { x = 1 } else { x = 2 }");
    assert_parses(&src);
    assert_eq!(
        if_branches(&src),
        tags(&[
            &["unwrap b", "test b.hp < 3", "bind target = nearest(b)"],
            &[]
        ])
    );
    first_stmt(&src, |s| {
        let Stmt::If(i) = s else { panic!("an If") };
        assert!(!i.is_plain());
    });
}

#[test]
fn a_chain_of_plain_tests_is_allowed() {
    let src = body("if a, b { x = 1 }");
    assert_parses(&src);
    assert_eq!(if_branches(&src), tags(&[&["test a", "test b"]]));
}

#[test]
fn commas_in_a_call_or_a_tuple_belong_to_the_expression() {
    let src = body("if f(a, b), (c, d) == e, [g, h][0] { x = 1 }");
    assert_parses(&src);
    assert_eq!(
        if_branches(&src),
        tags(&[&["test f(a, b)", "test (c, d) == e", "test [g, h][0]"]])
    );
}

#[test]
fn a_bind_clause_ends_at_its_comma() {
    let src = body("if let x = a, b { x = 1 }");
    assert_parses(&src);
    assert_eq!(if_branches(&src), tags(&[&["bind x = a", "test b"]]));
}

#[test]
fn a_spawn_may_be_bound_mid_chain() {
    let src = body("if a, let k = spawn K(hp: 1) in ks, k.hp > 0 { x = 1 }");
    assert_parses(&src);
    assert_eq!(
        if_branches(&src),
        tags(&[&["test a", "bind k = spawn K(hp: 1) in ks", "test k.hp > 0"]])
    );
}

#[test]
fn else_if_takes_a_chain() {
    let src = body(
        "if a { x = 1 } else if let b, b > 1 { x = 2 } else if let c = d { x = 3 } else { x = 4 }",
    );
    assert_parses(&src);
    assert_eq!(
        if_branches(&src),
        tags(&[
            &["test a"],
            &["unwrap b", "test b > 1"],
            &["bind c = d"],
            &[]
        ])
    );
}

#[test]
fn the_bind_form_takes_else_if() {
    let src = body("if let s = b { x = 1 } else if c { x = 2 }");
    assert_parses(&src);
    assert_eq!(if_branches(&src), tags(&[&["bind s = b"], &["test c"]]));
}

#[test]
fn a_chain_may_wrap_after_a_comma() {
    let src = "proc p() {\n  if let b,\n     b < 3 {\n    x = 1\n  }\n}\n";
    assert_parses(src);
    assert_eq!(if_branches(src), tags(&[&["unwrap b", "test b < 3"]]));
}

#[test]
fn a_trailing_comma_is_refused() {
    assert_error_at(&body("if a, { x = 1 }"), Code::Syntax, (2, 9));
}

#[test]
fn a_trailing_comma_after_a_long_chain_is_refused() {
    assert_error_at(&body("if a, b, { x = 1 }"), Code::Syntax, (2, 12));
}

#[test]
fn a_leading_comma_is_refused() {
    assert_error_at(&body("if , a { x = 1 }"), Code::Syntax, (2, 6));
}

#[test]
fn a_chain_is_not_an_expression() {
    assert_error_at(&body("x = if a, b { 1 } else { 2 }"), Code::Syntax, (2, 11));
}

// ---- guard ----------------------------------------------------------------

/// A guard's clauses as tags, and its else block's text.
fn guard(src: &str) -> (Vec<String>, String) {
    first_stmt(src, |s| {
        let Stmt::Guard(g) = s else {
            panic!("a guard: {src:?}")
        };
        (
            g.clauses().iter().map(tag).collect(),
            g.else_block()
                .map_or(String::new(), |b| b.0.text().trim().to_owned()),
        )
    })
}

#[test]
fn guard_unwraps_and_tests() {
    let src = body("guard let b, b < 3 else { return }");
    assert_parses(&src);
    assert_eq!(
        guard(&src),
        (
            vec!["unwrap b".to_owned(), "test b < 3".to_owned()],
            "{ return }".to_owned()
        )
    );
}

#[test]
fn guard_takes_a_plain_test() {
    let src = body("guard a else { return }");
    assert_parses(&src);
    assert_eq!(guard(&src).0, vec!["test a".to_owned()]);
}

#[test]
fn guard_binds() {
    let src = body("guard let x = f(), let k = spawn K in ks else { return }");
    assert_parses(&src);
    assert_eq!(
        guard(&src).0,
        vec![
            "bind x = f()".to_owned(),
            "bind k = spawn K in ks".to_owned()
        ]
    );
}

#[test]
fn a_guard_runs_on_into_the_rest_of_its_block() {
    let src = "proc p() {\n  guard let b else { return }\n  b.hp = 1\n}\n";
    assert_parses(src);
    let p = parse("t.ldh", src);
    let file = p.file();
    let body = file
        .items()
        .next()
        .unwrap()
        .callable()
        .unwrap()
        .body()
        .unwrap();
    assert_eq!(body.stmts().count(), 2);
}

#[test]
fn guard_needs_its_else() {
    assert_error_at(&body("guard let b { x = 1 }"), Code::Syntax, (2, 15));
}

#[test]
fn guard_needs_a_condition() {
    assert_error_at(&body("guard else { return }"), Code::ReservedName, (2, 9));
}

#[test]
fn guard_refuses_a_trailing_comma() {
    assert_error_at(
        &body("guard a, else { return }"),
        Code::ReservedName,
        (2, 12),
    );
}

#[test]
fn guard_is_reserved() {
    assert_error_at(&body("var guard = 1"), Code::ReservedName, (2, 7));
}

#[test]
fn guard_is_reserved_as_an_item_name() {
    assert_error_at("proc guard() {\n}\n", Code::ReservedName, (1, 6));
}

#[test]
fn guard_is_a_statement_not_an_expression() {
    assert_error_at(
        &body("x = guard a else { return }"),
        Code::ReservedName,
        (2, 7),
    );
}

#[test]
fn guard_as_an_arm_body_is_a_statement_in_an_arm() {
    assert_error_at(
        &body("match a {\n    1 => guard a else { return }\n  }"),
        Code::StatementInArm,
        (3, 10),
    );
}

// ---- recovery: a half-written chain loses nothing after it ----------------

/// `stmt` broken, then a statement and a second item that must survive:
/// one error, at `at`, the tree reprints byte for byte, and both the
/// statement after and the next proc are still read.
#[track_caller]
fn recovers(stmt: &str, at: (u32, u32)) {
    let src = format!("proc p() {{\n  {stmt}\n  y = 2\n}}\nproc q() {{\n  z = 3\n}}\n");
    let errs = errors(&src);
    assert_eq!(errs.len(), 1, "{src:?}: {errs:#?}");
    assert_eq!(
        (errs[0].primary.line, errs[0].primary.col),
        at,
        "{src:?}: {errs:#?}"
    );
    let p = parse("t.ldh", &src);
    assert_eq!(p.reprint(), src);
    let file = p.file();
    let items: Vec<_> = file.items().collect();
    assert_eq!(items.len(), 2, "{src:?}");
    let last = items[0]
        .callable()
        .and_then(|c| c.body())
        .and_then(|b| b.stmts().last())
        .map(|s| s.syntax().text().trim().to_owned());
    assert_eq!(last.as_deref(), Some("y = 2"), "{src:?}");
    let q = items[1].callable().and_then(|c| c.body()).unwrap();
    assert_eq!(q.stmts().count(), 1, "{src:?}");
}

#[test]
fn if_let_with_no_name_recovers() {
    recovers("if let { x = 1 }", (2, 10));
}

#[test]
fn a_trailing_comma_recovers() {
    recovers("if a, { x = 1 }", (2, 9));
}

#[test]
fn a_leading_comma_recovers() {
    recovers("if , a { x = 1 }", (2, 6));
}

#[test]
fn a_guard_with_no_else_recovers() {
    recovers("guard let b { x = 1 }", (2, 15));
}

#[test]
fn a_guard_with_no_condition_recovers() {
    recovers("guard else { return }", (2, 9));
}

#[test]
fn a_trailing_comma_before_a_guards_else_recovers() {
    recovers("guard a, else { return }", (2, 12));
}

#[test]
fn a_chain_cut_off_at_the_line_end_recovers() {
    recovers("guard let b", (2, 14));
}
