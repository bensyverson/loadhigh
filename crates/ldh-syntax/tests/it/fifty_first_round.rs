//! Rulings ▸ Fifty-first round 12 and 16, syntax side (optional chaining,
//! project/2026-11-11-optional-chaining-design.md ▸ P1), as
//! scripts/test_ldh_grammar_fifty_first.py pins them for the Python
//! checker: `?.` is one token after a postfix expression, followed by a
//! name, and the postfix operators go on after it; `??` is binary,
//! right-associative, below `.. ..=` and above the comparisons, and an
//! unparenthesized arithmetic, shift or bitwise operand of it is refused
//! with both readings shown. A chain may be assigned and called. The views
//! tell `?.` from `.` and show `??`.

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::ast::{Expr, PlaceSeg, Stmt};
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

/// The first error, asserted to be `code` at `at`.
#[track_caller]
fn error_at(src: &str, code: Code, at: (u32, u32)) -> Diagnostic {
    let errs = errors(src);
    assert!(!errs.is_empty(), "{src:?}: no error");
    let d = errs[0].clone();
    assert_eq!(d.code, code, "{src:?}: {d:#?}");
    assert_eq!((d.primary.line, d.primary.col), at, "{src:?}: {d:#?}");
    d
}

#[track_caller]
fn assert_refused(src: &str) {
    assert!(!errors(src).is_empty(), "{src:?} was accepted");
}

/// An expression as a short S-expression: `(?. b vx)`, `(?? a b)`.
fn sexp(e: Expr<'_>) -> String {
    match e {
        Expr::OptField(f) => format!(
            "(?. {} {})",
            f.base().map_or("_".into(), sexp),
            f.name().map_or("_", |n| n.text)
        ),
        Expr::Coalesce(c) => format!(
            "(?? {} {})",
            c.lhs().map_or("_".into(), sexp),
            c.rhs().map_or("_".into(), sexp)
        ),
        Expr::Field(f) => format!(
            "(. {} {})",
            f.base().map_or("_".into(), sexp),
            f.name().map_or("_", |n| n.text)
        ),
        Expr::Binary(b) => format!(
            "({:?} {} {})",
            b.op().unwrap(),
            b.lhs().map_or("_".into(), sexp),
            b.rhs().map_or("_".into(), sexp)
        ),
        other => other.syntax().text().trim().to_owned(),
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

/// The shape of `expr` as the value of `x = …` in a proc.
fn value(expr: &str) -> String {
    let src = body(&format!("x = {expr}"));
    assert_parses(&src);
    first_stmt(&src, |s| match s {
        Stmt::Assign(a) => sexp(a.value().expect("a value")),
        _ => panic!("an assignment"),
    })
}

/// The segments of the place a statement assigns or calls.
fn segments(stmt: &str) -> Vec<String> {
    let src = body(stmt);
    assert_parses(&src);
    first_stmt(&src, |s| {
        let place = match s {
            Stmt::Assign(a) => a.place(),
            Stmt::Call(c) => c.callee(),
            _ => panic!("an assignment or a call"),
        }
        .expect("a place");
        place
            .segments()
            .iter()
            .map(|s| match s {
                PlaceSeg::Field(n) => format!(".{}", n.text),
                PlaceSeg::OptField(n) => format!("?.{}", n.text),
                PlaceSeg::Index(e) => format!("[{}]", e.syntax().text()),
            })
            .collect()
    })
}

// ---- ?. ------------------------------------------------------------------

#[test]
fn a_chain_reads_a_field() {
    assert_eq!(value("b?.vx"), "(?. b vx)");
}

#[test]
fn postfix_operators_go_on_after_a_chain() {
    assert_eq!(value("bs[0]?.pos.y"), "(. (?. bs[0] pos) y)");
}

#[test]
fn a_chain_chains() {
    assert_eq!(value("a?.target?.hp"), "(?. (?. a target) hp)");
}

#[test]
fn a_call_through_a_chain_is_an_expression() {
    assert_eq!(value("b?.hist.pop()"), "b?.hist.pop()");
    assert_parses(&body("x = b?.hist.pop()"));
}

#[test]
fn a_call_through_a_chain_is_a_statement() {
    assert_eq!(segments("b?.hist.push(3)"), ["?.hist", ".push"]);
}

#[test]
fn a_chain_may_be_assigned() {
    assert_eq!(
        segments("walkers[0]?.squashed = true"),
        ["[0]", "?.squashed"]
    );
}

#[test]
fn a_chain_may_be_compound_assigned() {
    assert_eq!(segments("w?.hp -= 1"), ["?.hp"]);
    assert_eq!(segments("b?.pos.x +|= 2"), ["?.pos", ".x"]);
}

#[test]
fn a_test_sets_and_expects_through_a_chain() {
    assert_parses(
        "test t \"x\" {\n  set walkers[0]?.pos = (64, 120)\n  expect paddles[0]?.pos.y == 8\n}\n",
    );
}

#[test]
fn if_let_takes_a_chain() {
    assert_parses(&body("if let y = paddles[0]?.pos.y { x = y }"));
}

#[test]
fn a_space_before_the_chain_is_allowed() {
    assert_eq!(value("b ?.vx"), "(?. b vx)");
}

#[test]
fn a_chain_needs_a_name_after_it() {
    assert_refused(&body("x = b?.(1)"));
    assert_refused(&body("x = b?.[0]"));
    assert_refused(&body("x = b?."));
}

#[test]
fn there_is_no_optional_subscript() {
    assert_refused(&body("x = b?[0]"));
}

#[test]
fn a_space_inside_the_token_breaks_it() {
    assert_refused(&body("x = b?. vx"));
}

#[test]
fn a_reserved_word_is_no_field_after_a_chain() {
    error_at(&body("x = b?.map"), Code::ReservedName, (2, 10));
}

#[test]
fn an_optional_type_still_parses() {
    assert_parses("proc f(b: Ball?) {\n  var c: Ball? = none\n}\n");
}

#[test]
fn a_chain_in_a_template_hole() {
    assert_parses(&body("text \"{b?.hp ?? 0}\" at (0, 0)"));
}

#[test]
fn the_chain_token_lexes_whole() {
    let (toks, _) = ldh_syntax::lex("b?.vx ?? 0");
    let kinds: Vec<_> = toks
        .iter()
        .filter(|t| !t.kind.is_trivia())
        .map(|t| t.kind)
        .collect();
    use ldh_syntax::TokenKind as T;
    assert_eq!(
        kinds,
        [
            T::Ident,
            T::QuestionDot,
            T::Ident,
            T::QuestionQuestion,
            T::Int
        ]
    );
}

// ---- ?? ------------------------------------------------------------------

#[test]
fn coalesce_is_right_associative() {
    assert_eq!(value("a ?? b ?? c"), "(?? a (?? b c))");
}

#[test]
fn coalesce_binds_above_the_comparisons() {
    assert_eq!(value("p?.hp ?? 0 == 3"), "(Eq (?? (?. p hp) 0) 3)");
}

#[test]
fn coalesce_binds_below_a_range() {
    assert_eq!(value("a ?? 0..3"), "(?? a (Range 0 3))");
}

#[test]
fn parenthesized_arithmetic_is_allowed_on_either_side() {
    assert_parses(&body("x = p?.hp ?? (0 + 1)"));
    assert_parses(&body("x = (p?.hp ?? 0) + 1"));
    assert_parses(&body("x = (a + 1) ?? 0"));
}

#[test]
fn a_cast_binds_tighter() {
    assert_eq!(value("x ?? 0 as u8"), "(?? x 0 as u8)");
}

#[test]
fn a_unary_operand_is_fine() {
    assert_parses(&body("x = x ?? -1"));
    assert_parses(&body("x = x ?? ~1"));
}

#[test]
fn an_implicit_member_may_follow() {
    assert_parses(&body("d = b?.facing ?? .down"));
}

#[test]
fn a_line_may_break_after_coalesce() {
    assert_eq!(value("a ??\n    0"), "(?? a 0)");
}

#[test]
fn arithmetic_on_the_right_is_refused_showing_both_readings() {
    let d = error_at(&body("x = p?.hp ?? 0 + 1"), Code::Syntax, (2, 18));
    assert!(d.message.contains("p?.hp ?? (0 + 1)"), "{}", d.message);
    assert!(d.message.contains("(p?.hp ?? 0) + 1"), "{}", d.message);
}

#[test]
fn arithmetic_on_the_left_is_refused_showing_both_readings() {
    let d = error_at(&body("x = a + 1 ?? 0"), Code::Syntax, (2, 13));
    assert!(d.message.contains("(a + 1) ?? 0"), "{}", d.message);
    assert!(d.message.contains("a + (1 ?? 0)"), "{}", d.message);
}

#[test]
fn every_arithmetic_shift_and_bitwise_operator_is_refused() {
    for op in [
        "+", "-", "+|", "-|", "*", "/", "%", "<<", ">>", "&", "^", "|",
    ] {
        error_at(&body(&format!("x = a ?? b {op} c")), Code::Syntax, (2, 14));
        error_at(
            &body(&format!("x = b {op} c ?? a")),
            Code::Syntax,
            (2, 12 + op.len() as u32),
        );
    }
}

#[test]
fn the_first_operator_of_the_right_operand_is_named() {
    let d = error_at(&body("x = a ?? b * 2 + c"), Code::Syntax, (2, 14));
    assert!(d.message.contains("(a ?? b) * 2 + c"), "{}", d.message);
}

#[test]
fn a_middle_operand_is_a_left_operand() {
    error_at(&body("x = a ?? b * 2 ?? c"), Code::Syntax, (2, 18));
}

#[test]
fn arithmetic_in_a_template_hole_is_refused() {
    let errs = errors(&body("text \"{b?.hp ?? 0 + 1}\" at (0, 0)"));
    assert!(
        errs.iter().any(|d| d.message.contains("b?.hp ?? (0 + 1)")),
        "{errs:#?}"
    );
}

/// Found by the drift test: an operand that takes no token, after an
/// arithmetic one, once sliced the source backwards and panicked.
#[test]
fn a_missing_operand_after_a_mixed_one_is_refused_without_panicking() {
    for src in [
        "x = ?? a",
        "x = ?? 0 + 1",
        "x = a ?? ?? b",
        "x = a ??",
        "x = a + 1 ??",
        "x = a + 1 ?? ?? b",
        "x = a ?? b + 1 ??",
        "x = a + 1 ?? )",
    ] {
        assert_refused(&body(src));
    }
}

#[test]
fn a_long_coalesce_chain_does_not_overflow() {
    let chain = vec!["a"; 3000].join(" ?? ");
    let _ = errors(&body(&format!("x = {chain}")));
}
