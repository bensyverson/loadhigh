//! Expressions: ldh.lark's `?expr` chain and `rhs`, with the recoveries
//! 02 ▸ Notes names for `and`/`or`/`not` (D-LOGIC-SPELLING) and the Python
//! and C conditionals (D-COND-SPELLING).

use ldh_diag::{Code, Diagnostic};

use super::Parser;
use super::forms::{args_paren, ty};
use super::items::node;
use super::stmts::wait_expr;
use crate::keyword::is_reserved;
use crate::syntax_kind::NodeKind as N;
use crate::token::TokenKind as T;

/// A right-hand side: an expression, `await …` or `spawn …`.
pub(super) fn rhs(p: &mut Parser) {
    match p.text() {
        "await" => node(p, N::AwaitExpr, |p| {
            p.bump();
            wait_expr(p);
        }),
        "spawn" => node(p, N::SpawnExpr, spawn_tail),
        _ => expr(p),
    }
}

/// `spawn IDENT ("(" args ")")? ("in" IDENT)?`, at `spawn`.
pub(super) fn spawn_tail(p: &mut Parser) {
    p.bump();
    p.name();
    if p.at(T::LParen) {
        args_paren(p);
    }
    if p.eat_word("in") {
        p.name();
    }
}

/// An expression could start at the current token.
pub(super) fn at_expr_start(p: &Parser) -> bool {
    match p.kind() {
        Some(T::Ident) => {
            !is_reserved(p.text())
                || matches!(p.text(), "true" | "false" | "none" | "back" | "map" | "if")
        }
        Some(
            T::Int
            | T::Hex
            | T::Bin
            | T::Fixed
            | T::String
            | T::Char
            | T::LParen
            | T::LBrack
            | T::Minus
            | T::Tilde
            | T::Bang,
        ) => true,
        _ => false,
    }
}

pub(super) fn expr(p: &mut Parser) {
    let start = p.cur_range().0;
    let cp = p.checkpoint();
    or_expr(p);
    if p.at_word("if") {
        conditional(p, start, cp, Conditional::Python);
    } else if p.at(T::Question) {
        conditional(p, start, cp, Conditional::C);
    }
}

/// The two conditionals LoadHigh spells `if c { a } else { b }`.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Conditional {
    /// `a if c else b`
    Python,
    /// `c ? a : b`
    C,
}

/// At the `if` or `?` after a first operand that began at `start`: parses
/// the rest and reports D-COND-SPELLING at the operator, with the fix that
/// rewrites the whole expression.
fn conditional(p: &mut Parser, start: usize, cp: crate::cst::Checkpoint, form: Conditional) {
    let first = text_since(p, start);
    let at = p.cur_range();
    p.start_at(cp, N::IfExpr);
    p.bump();
    let second_start = p.cur_range().0;
    or_expr(p);
    let second = text_since(p, second_start);
    let separated = match form {
        Conditional::Python => p.eat_word("else"),
        Conditional::C => p.eat(T::Colon),
    };
    if separated {
        let third_start = p.cur_range().0;
        or_expr(p);
        let third = text_since(p, third_start);
        let (written, c, a) = match form {
            Conditional::Python => ("a if c else b", second, first),
            Conditional::C => ("c ? a : b", first, second),
        };
        let end = p.prev_range(1).1;
        let old = p.source()[start..end].to_owned();
        let d = Diagnostic::from_catalog(
            Code::CondSpelling,
            p.span(at.0, at.1),
            &[("written", written), ("canonical", "if c { a } else { b }")],
        )
        .expect("08's template")
        .with_fix(
            p.span(start, end),
            old,
            format!("if {c} {{ {a} }} else {{ {third} }}"),
        )
        .expect("D-COND-SPELLING is fixable");
        p.coded(d);
    } else {
        p.error(if form == Conditional::Python {
            "else"
        } else {
            "`:`"
        });
    }
    p.finish();
}

/// The source text from `start` to the end of the last token bumped; empty
/// if nothing was bumped since (an operand that failed to parse).
fn text_since(p: &Parser, start: usize) -> String {
    let end = p.prev_range(1).1;
    p.source().get(start..end).unwrap_or("").to_owned()
}

/// D-LOGIC-SPELLING at the current word, read as `op` from here on.
fn logic_spelling(p: &mut Parser, op: &str) {
    let word = p.text();
    let (start, end) = p.cur_range();
    let d = Diagnostic::from_catalog(
        Code::LogicSpelling,
        p.span(start, end),
        &[("word", word), ("op", op)],
    )
    .expect("08's template")
    .with_fix(p.span(start, end), word, op)
    .expect("D-LOGIC-SPELLING is fixable");
    p.coded(d);
    p.bump();
}

/// A left-associative level: `sub (op sub)*`.
fn binary(p: &mut Parser, ops: &[T], words: &[(&str, &str)], sub: fn(&mut Parser)) {
    let cp = p.checkpoint();
    sub(p);
    loop {
        if p.kind().is_some_and(|k| ops.contains(&k)) {
            p.start_at(cp, N::BinExpr);
            p.bump();
        } else if let Some((_, op)) = words.iter().find(|(w, _)| p.at_word(w)) {
            p.start_at(cp, N::BinExpr);
            logic_spelling(p, op);
        } else {
            return;
        }
        sub(p);
        p.finish();
    }
}

fn or_expr(p: &mut Parser) {
    binary(p, &[T::PipePipe], &[("or", "||")], and_expr);
}

fn and_expr(p: &mut Parser) {
    binary(p, &[T::AmpAmp], &[("and", "&&")], not_expr);
}

fn not_expr(p: &mut Parser) {
    let spelled_not = p.at_word("not") && !p.nth_term(1) && starts_operand(p.nth(1), p.nth_text(1));
    if p.at(T::Bang) || spelled_not {
        node(p, N::UnaryExpr, |p| {
            if spelled_not {
                logic_spelling(p, "!");
            } else {
                p.bump();
            }
            not_expr(p);
        });
    } else {
        cmp_expr(p);
    }
}

fn starts_operand(kind: Option<T>, text: &str) -> bool {
    match kind {
        Some(T::Ident) => !matches!(text, "and" | "or"),
        Some(
            T::Int
            | T::Hex
            | T::Bin
            | T::Fixed
            | T::String
            | T::Char
            | T::LParen
            | T::LBrack
            | T::Minus
            | T::Tilde
            | T::Bang,
        ) => true,
        _ => false,
    }
}

/// Non-associative: `range (cmp_op range)?` or `range is IDENT`.
fn cmp_expr(p: &mut Parser) {
    let cp = p.checkpoint();
    range_expr(p);
    if matches!(
        p.kind(),
        Some(T::Lt | T::Le | T::Gt | T::Ge | T::EqEq | T::Neq)
    ) {
        p.start_at(cp, N::BinExpr);
        p.bump();
        range_expr(p);
        p.finish();
    } else if p.at_word("is") {
        p.start_at(cp, N::IsExpr);
        p.bump();
        p.name();
        p.finish();
    }
}

fn range_expr(p: &mut Parser) {
    let cp = p.checkpoint();
    bit_expr(p);
    if matches!(p.kind(), Some(T::DotDot | T::DotDotEq)) {
        p.start_at(cp, N::BinExpr);
        p.bump();
        bit_expr(p);
        p.finish();
    }
}

fn bit_expr(p: &mut Parser) {
    binary(p, &[T::Amp, T::Caret, T::Pipe], &[], shift_expr);
}

fn shift_expr(p: &mut Parser) {
    binary(p, &[T::Shl, T::Shr], &[], add_expr);
}

fn add_expr(p: &mut Parser) {
    binary(p, &[T::Plus, T::Minus, T::SatAdd, T::SatSub], &[], mul_expr);
}

fn mul_expr(p: &mut Parser) {
    binary(p, &[T::Star, T::Slash, T::Percent], &[], cast_expr);
}

fn cast_expr(p: &mut Parser) {
    let cp = p.checkpoint();
    unary(p);
    if p.at_word("as") || p.at(T::AsBang) {
        p.start_at(cp, N::CastExpr);
        p.bump();
        ty(p);
        p.finish();
    }
}

fn unary(p: &mut Parser) {
    if matches!(p.kind(), Some(T::Minus | T::Tilde)) {
        node(p, N::UnaryExpr, |p| {
            p.bump();
            unary(p);
        });
    } else {
        postfix(p);
    }
}

fn postfix(p: &mut Parser) {
    let cp = p.checkpoint();
    if !primary(p) {
        return;
    }
    loop {
        match p.kind() {
            Some(T::Dot) => {
                let map = p.nth_text(1) == "map" && !p.nth_term(1);
                p.start_at(cp, if map { N::MapOf } else { N::FieldExpr });
                p.bump();
                if map {
                    p.bump();
                } else {
                    p.name();
                }
            }
            Some(T::LBrack) => {
                p.start_at(cp, N::IndexExpr);
                p.bump();
                expr(p);
                p.expect(T::RBrack, "`]`");
            }
            Some(T::LParen) => {
                p.start_at(cp, N::CallExpr);
                args_paren(p);
            }
            _ => return,
        }
        p.finish();
    }
}

/// A primary expression; false (after an error) if none starts here.
fn primary(p: &mut Parser) -> bool {
    match p.kind() {
        Some(T::Int | T::Hex | T::Bin | T::Fixed | T::String | T::Char) => {
            node(p, N::Literal, |p| p.bump());
        }
        Some(T::Ident) => match p.text() {
            "true" | "false" | "none" | "back" => node(p, N::Literal, |p| p.bump()),
            "map" => node(p, N::SceneMap, |p| p.bump()),
            "if" => if_expr(p),
            w if is_reserved(w) => {
                p.reserved_word();
                p.bump();
                p.error("an expression");
            }
            _ => node(p, N::NameRef, |p| p.bump()),
        },
        Some(T::LParen) => {
            let cp = p.checkpoint();
            p.bump();
            expr(p);
            let tuple = p.at(T::Comma);
            p.start_at(cp, if tuple { N::TupleExpr } else { N::ParenExpr });
            while p.eat(T::Comma) {
                expr(p);
            }
            p.expect(T::RParen, "`)`");
            p.finish();
        }
        Some(T::LBrack) => node(p, N::ListExpr, |p| {
            p.bump();
            p.comma_list(T::RBrack, false, true, expr);
            p.expect(T::RBrack, "`]`");
        }),
        _ => {
            p.error("an expression");
            return false;
        }
    }
    true
}

/// `if expr { expr TERM? } else ({ expr TERM? } | if_expr)`.
fn if_expr(p: &mut Parser) {
    node(p, N::IfExpr, |p| {
        p.bump();
        expr(p);
        braced_expr(p);
        p.expect_word("else");
        if p.at_word("if") {
            if_expr(p);
        } else {
            braced_expr(p);
        }
    });
}

fn braced_expr(p: &mut Parser) {
    p.expect(T::LBrace, "`{`");
    expr(p);
    p.eat_term();
    p.expect(T::RBrace, "`}`");
}
