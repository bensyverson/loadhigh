//! Rulings ▸ Fifty-second round 1, syntax side (question 384; plan
//! project/2026-11-11-hard-line-plan.md), as
//! scripts/test_ldh_grammar_fifty_second.py pins them for the Python
//! checker: the wrapping operators `+%`, `-%` and `*%`, a wrap meant on
//! purpose, are one token each and bind as their plain operators do, as
//! `+|` binds with `+`; their compound forms are `+%=`, `-%=` and `*%=`. The
//! remainder `%` and `%=` are unchanged, and `a +% b` never reads as
//! `a + %b`.

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::ast::{BinOp, Expr, Stmt};
use ldh_syntax::{TokenKind as K, check, lex, parse};

fn errors(src: &str) -> Vec<Diagnostic> {
    check("t.ldh", src).errors().to_vec()
}

/// `stmt` as the one statement of a proc: it starts at 2:3.
fn body(stmt: &str) -> String {
    format!("proc p() {{\n  {stmt}\n}}\n")
}

fn kinds(src: &str) -> Vec<K> {
    lex(src)
        .0
        .into_iter()
        .map(|t| t.kind)
        .filter(|k| *k != K::Whitespace)
        .collect()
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

/// An expression as a short S-expression: `(WrapAdd a b)`.
fn sexp(e: Expr<'_>) -> String {
    match e {
        Expr::Binary(b) => format!(
            "({:?} {} {})",
            b.op().unwrap(),
            b.lhs().map_or("_".into(), sexp),
            b.rhs().map_or("_".into(), sexp)
        ),
        other => other.syntax().text().trim().to_owned(),
    }
}

fn first_stmt<R>(src: &str, f: impl FnOnce(Stmt<'_>) -> R) -> R {
    let p = parse("t.ldh", src);
    let file = p.file();
    let item = file.items().next().unwrap();
    let body = item.callable().unwrap().body().unwrap();
    let s = body.stmts().next().expect("a statement");
    f(s)
}

/// The shape of `expr` as the value of `x = …` in a proc.
fn value(expr: &str) -> String {
    let src = body(&format!("x = {expr}"));
    assert_parses(&src);
    first_stmt(&src, |s| match s {
        Stmt::Assign(a) => sexp(a.value().expect("a value")),
        _ => panic!("an assignment"),
    })
}

/// The operator of the compound assignment `stmt`.
fn compound_op(stmt: &str) -> Option<BinOp> {
    let src = body(stmt);
    assert_parses(&src);
    first_stmt(&src, |s| match s {
        Stmt::Assign(a) => a.op(),
        _ => panic!("an assignment"),
    })
}

// ---- tokens ----------------------------------------------------------------

#[test]
fn each_wrapping_operator_is_one_token() {
    assert_eq!(
        kinds("+%= -%= *%= +% -% *% % %="),
        [
            K::WrapAddEq,
            K::WrapSubEq,
            K::WrapMulEq,
            K::WrapAdd,
            K::WrapSub,
            K::WrapMul,
            K::Percent,
            K::PercentEq,
        ]
    );
}

#[test]
fn a_wrap_needs_no_spaces_and_is_never_a_sum_and_a_remainder() {
    assert_eq!(kinds("a+%b"), [K::Ident, K::WrapAdd, K::Ident]);
    assert_eq!(kinds("a +%b"), [K::Ident, K::WrapAdd, K::Ident]);
    assert_eq!(kinds("a*%b"), [K::Ident, K::WrapMul, K::Ident]);
    assert_eq!(kinds("x+%=1"), [K::Ident, K::WrapAddEq, K::Int]);
}

#[test]
fn the_remainder_is_unchanged() {
    assert_eq!(kinds("a % b"), [K::Ident, K::Percent, K::Ident]);
    assert_eq!(kinds("a%b"), [K::Ident, K::Percent, K::Ident]);
    assert_eq!(kinds("x %= y"), [K::Ident, K::PercentEq, K::Ident]);
    assert_eq!(value("a % b"), "(Rem a b)");
}

// ---- precedence ------------------------------------------------------------

#[test]
fn each_binds_as_its_plain_operator() {
    assert_eq!(value("a +% b"), "(WrapAdd a b)");
    assert_eq!(value("a -% b"), "(WrapSub a b)");
    assert_eq!(value("a *% b"), "(WrapMul a b)");
    assert_eq!(value("a +% b * c"), "(WrapAdd a (Mul b c))");
    assert_eq!(value("a *% b + c"), "(Add (WrapMul a b) c)");
    assert_eq!(value("a + b -% c"), "(WrapSub (Add a b) c)");
    assert_eq!(value("a -% b +| c"), "(SatAdd (WrapSub a b) c)");
    assert_eq!(value("a % b *% c"), "(WrapMul (Rem a b) c)");
    assert_eq!(value("a +% b << 1"), "(Shl (WrapAdd a b) 1)");
}

#[test]
fn a_negative_operand_follows_a_wrap() {
    assert_eq!(value("a +% -b"), "(WrapAdd a -b)");
    assert_eq!(value("a*%-1"), "(WrapMul a -1)");
}

#[test]
fn a_line_ending_in_a_wrap_continues() {
    assert_eq!(value("a +%\n    b"), "(WrapAdd a b)");
    assert_eq!(value("a *%\n    b"), "(WrapMul a b)");
    assert_eq!(compound_op("x +%=\n    1"), Some(BinOp::WrapAdd));
}

#[test]
fn a_line_starting_with_a_wrap_is_refused() {
    // As a line starting with `+` or `%`: the line before has ended.
    let errs = errors(&body("x = a\n  +% b"));
    assert!(!errs.is_empty(), "accepted");
    assert_eq!(errs[0].code, Code::Syntax);
    assert_eq!((errs[0].primary.line, errs[0].primary.col), (3, 3));
}

// ---- compound assignment ---------------------------------------------------

#[test]
fn each_compound_form_assigns_its_wrap() {
    assert_eq!(compound_op("x +%= 1"), Some(BinOp::WrapAdd));
    assert_eq!(compound_op("x -%= y"), Some(BinOp::WrapSub));
    assert_eq!(compound_op("x *%= 2"), Some(BinOp::WrapMul));
    assert_eq!(compound_op("x %= y"), Some(BinOp::Rem));
    assert_eq!(compound_op("v.x +%= 1"), Some(BinOp::WrapAdd));
}

// ---- `??` ------------------------------------------------------------------

#[test]
fn a_wrap_beside_a_default_needs_parentheses() {
    for op in ["+%", "-%", "*%"] {
        let d = &errors(&body(&format!("x = a ?? b {op} c")))[0];
        assert_eq!(d.code, Code::Syntax, "{op}");
        assert_eq!((d.primary.line, d.primary.col), (2, 14), "{op}");
        assert!(
            d.message.contains(&format!("a ?? (b {op} c)")),
            "{}",
            d.message
        );
        let d = &errors(&body(&format!("x = b {op} c ?? a")))[0];
        assert_eq!(d.code, Code::Syntax, "{op}");
        assert!(
            d.message.contains(&format!("(b {op} c) ?? a")),
            "{}",
            d.message
        );
    }
    assert_parses(&body("x = a ?? (b +% c)"));
}
