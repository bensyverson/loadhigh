//! Conditions: the `if_stmt`, `guard_stmt` and `cond` (rulings ▸
//! Forty-seventh round 8, 9 and 13). A condition is clauses separated by
//! commas, each a direct child of its statement's node: a test is its
//! expression, `let PATTERN = e` a `LetClause` and `let NAME` an
//! `UnwrapClause`. No comma trails the last clause.

use super::Parser;
use super::exprs::{expr, spawn_tail};
use super::forms::pattern;
use super::items::node;
use super::stmts::{block, eat_joined};
use super::var_slip::CondOf;
use crate::syntax_kind::NodeKind as N;
use crate::token::TokenKind as T;

/// What a condition holds, which picks its `if`'s node.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Shape {
    /// One clause, `let PATTERN = e`: the `if let` the grammar always had.
    OneBind,
    Other,
}

/// `if CLAUSES { } (else if CLAUSES { })* (else { })?`. The one-clause
/// `if let PATTERN = e { } (else { })?` is an `IfLet`, as it was before
/// conditions chained; every other `if` is an `IfStmt`.
pub(super) fn if_stmt(p: &mut Parser) {
    let cp = p.checkpoint();
    p.bump();
    let mut one_bind = condition(p, CondOf::If) == Shape::OneBind;
    p.cond_end = Some(p.pos);
    block(p);
    while eat_joined(p, "else") {
        if p.eat_word("if") {
            one_bind = false;
            condition(p, CondOf::If);
            p.cond_end = Some(p.pos);
            block(p);
        } else {
            block(p);
            break;
        }
    }
    p.start_at(cp, if one_bind { N::IfLet } else { N::IfStmt });
    p.finish();
}

/// `guard CLAUSES else { }`.
pub(super) fn guard_stmt(p: &mut Parser) {
    node(p, N::GuardStmt, |p| {
        p.bump();
        condition(p, CondOf::Guard);
        if p.expect_word("else") {
            block(p);
        }
    });
}

/// `clause ("," clause)*`.
fn condition(p: &mut Parser, of: CondOf) -> Shape {
    let bind = clause(p, of);
    let mut chained = false;
    while p.eat(T::Comma) {
        chained = true;
        clause(p, of);
    }
    if bind && !chained {
        Shape::OneBind
    } else {
        Shape::Other
    }
}

/// One clause; true for `let PATTERN = e`. A `var` in `let`'s place is
/// D-VAR-IN-CONDITION, read as `let` (var_slip.rs).
fn clause(p: &mut Parser, of: CondOf) -> bool {
    if p.at_var_slip() {
        p.var_slip(of);
    } else if !p.at_word("let") {
        expr(p);
        return false;
    }
    if unwraps(p) {
        node(p, N::UnwrapClause, |p| {
            p.bump();
            p.name();
        });
        return false;
    }
    node(p, N::LetClause, |p| {
        p.bump();
        pattern(p);
        p.expect(T::Eq, "`=`");
        if p.at_word("spawn") {
            node(p, N::SpawnExpr, spawn_tail);
        } else {
            expr(p);
        }
    });
    true
}

/// At `let NAME` that goes on as no pattern: not `=`, `.` or `(` next, and
/// a word no pattern takes as a keyword (`_`, `none`, …), as
/// `let_unwrap: "let" IDENT` reads it (02 ▸ Conditions).
fn unwraps(p: &Parser) -> bool {
    p.nth(1) == Some(T::Ident)
        && !p.nth_term(1)
        && !matches!(p.nth_text(1), "_" | "true" | "false" | "none" | "back")
        && !matches!(p.nth(2), Some(T::Eq | T::Dot | T::LParen))
}
