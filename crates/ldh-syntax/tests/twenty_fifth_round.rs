//! Rulings ▸ Twenty-fifth round 1 (2026-11-09; leaf 4iXlod), as
//! scripts/test_ldh_grammar_check.py ▸ TwentyFifthRound pins it for the
//! Python checker: an enum member or union variant is written `.name` where
//! its type comes from context, or `Type.name` anywhere, in an expression and
//! in a pattern; a bare name in a pattern binds. `is` takes a variant the
//! same two ways (open question 35), and a `.` that touches no operand before
//! it starts an implicit member, never a field access (open question 36).

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::ast::{Expr, ItemKind, PatternShape, Stmt};
use ldh_syntax::{check, parse};

const UNION: &str = "union Action { Fight(target: u8), Fire, Heal(target: u8), Run }\n";

fn errors(src: &str) -> Vec<Diagnostic> {
    check("t.ldh", src).errors().to_vec()
}

fn assert_parses(src: &str) {
    let errs = errors(src);
    let described: Vec<String> = errs
        .iter()
        .map(|d| format!("{}:{}: {}", d.primary.line, d.primary.col, d.message))
        .collect();
    assert!(errs.is_empty(), "{src:?}: {described:?}");
}

fn first_code(src: &str) -> Code {
    errors(src)
        .first()
        .unwrap_or_else(|| panic!("{src:?} was accepted"))
        .code
}

/// The value of the top-level `let` in `src`.
fn top_let_value(src: &str, check: impl Fn(Expr<'_>)) {
    let p = parse("t.ldh", src);
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    let file = p.file();
    let item = file.items().find(|i| i.kind == ItemKind::Const).unwrap();
    check(item.binding().unwrap().init().unwrap());
}

#[test]
fn a_leading_dot_member_is_an_expression() {
    assert_parses(
        "proc f(d: Dir) {\n  let e: Dir = .down\n  face(.up)\n  if d == .left { turn(to: .right) }\n}\n",
    );
    top_let_value("let D: Dir = .down\n", |e| match e {
        Expr::Member(m) => assert_eq!(m.name().unwrap().text, "down"),
        _ => panic!("not an implicit member"),
    });
}

#[test]
fn a_leading_dot_variant_takes_a_payload() {
    assert_parses(&format!(
        "{UNION}proc f() {{\n  let a: Action = .Fight(target: 1)\n  let b = Action.Heal(target: 2)\n}}\n"
    ));
    top_let_value(
        &format!("{UNION}let A: Action = .Fight(target: 1)\n"),
        |e| {
            let Expr::Call(c) = e else {
                panic!("not a call")
            };
            assert!(matches!(c.callee(), Some(Expr::Member(_))));
            assert_eq!(c.args().count(), 1);
        },
    );
}

#[test]
fn a_leading_dot_pattern_names_a_member_or_variant() {
    let src = format!(
        "{UNION}fn cost(a: Action) -> u8 {{\n  match a {{\n    .Fight(t) => {{ return t }}\n    .Fire => {{ return 1 }}\n    Action.Heal(_) => {{ return 2 }}\n    .Run => {{ return 3 }}\n  }}\n  return 0\n}}\n"
    );
    assert_parses(&src);
    let p = parse("t.ldh", &src);
    let file = p.file();
    let item = file.items().find(|i| i.kind == ItemKind::Fn).unwrap();
    let body = item.callable().unwrap().body().unwrap();
    let Some(Stmt::Match(m)) = body.stmts().next() else {
        panic!("no match")
    };
    let shapes: Vec<String> = m
        .arms()
        .map(|a| match a.pattern().unwrap().shape() {
            PatternShape::Member { name, subs } => {
                format!(".{}/{}", name.text, subs.map_or(0, |s| s.len()))
            }
            PatternShape::Path { path, subs } => format!(
                "{}/{}",
                path.iter().map(|n| n.text).collect::<Vec<_>>().join("."),
                subs.map_or(0, |s| s.len())
            ),
            _ => "other".to_owned(),
        })
        .collect();
    assert_eq!(shapes, [".Fight/1", ".Fire/0", "Action.Heal/1", ".Run/0"]);
}

#[test]
fn a_leading_dot_pattern_nests_and_stands_in_if_let() {
    assert_parses(
        "union O { wrap(e: E), nothing }\nenum E { fire, ice }\nfn f(o: O) -> u8 {\n  if let .wrap(e) = o { return 1 }\n  match o {\n    .wrap(.fire) => { return 2 }\n    _ => { return 3 }\n  }\n  return 0\n}\n",
    );
}

/// Guard: `.25` lexes as one number, never a dot and a name.
#[test]
fn a_fixed_point_literal_with_a_leading_dot_is_still_a_number() {
    assert_parses("let X: fx = .25\n");
}

#[test]
fn a_leading_dot_member_stands_after_an_opening_bracket() {
    assert_parses("let L: Dir[2] = [.up, .down]\nproc f() {\n  g((.up), .left)\n}\n");
}

#[test]
fn a_dot_after_a_space_is_not_a_field_access() {
    assert_eq!(first_code("proc f() {\n  let a = b .c\n}\n"), Code::Syntax);
}

/// Guard: still the Twenty-third round's named error, since the `.` touches
/// `dialog` and so cannot start an implicit member.
#[test]
fn a_dot_touching_a_keyword_is_still_a_field_access() {
    assert_eq!(
        first_code("proc f() {\n  let r = await dialog.show()\n}\n"),
        Code::KeywordAsName
    );
}

#[test]
fn is_takes_a_dotted_or_qualified_variant() {
    let src =
        format!("{UNION}fn f(a: Action) -> bool {{\n  return a is .Fire || a is Action.Run\n}}\n");
    assert_parses(&src);
}

/// Refused with D-BARE-MEMBER and the fix `.Fire` since the ruling on open
/// question 35 (rulings ▸ Twenty-eighth round 1); it was D-SYNTAX at the
/// token after the name. twenty_eighth_round.rs pins the rest.
#[test]
fn is_with_a_bare_name_is_refused() {
    let src = format!("{UNION}fn f(a: Action) -> bool {{\n  return a is Fire\n}}\n");
    assert_eq!(first_code(&src), Code::BareMember);
}

/// Guard.
#[test]
fn a_dot_with_no_name_is_refused() {
    assert_eq!(
        first_code("proc f() {\n  let d: Dir = .\n}\n"),
        Code::Syntax
    );
}

/// Guard: a statement is never an expression.
#[test]
fn a_leading_dot_cannot_start_a_statement() {
    assert_eq!(first_code("proc f() {\n  .down\n}\n"), Code::Syntax);
}
