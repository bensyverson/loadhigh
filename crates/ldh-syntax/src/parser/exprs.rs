//! Expressions: the `?expr` chain and `rhs`, with the recoveries
//! 02 ▸ Notes names for `and`/`or`/`not` (D-LOGIC-SPELLING) and the Python
//! and C conditionals (D-COND-SPELLING, in conditional.rs).

use ldh_diag::{Code, Diagnostic};

use super::Parser;
use super::coalesce::{Ops, coal_expr};
use super::conditional::{Conditional, c_conditional_ahead, conditional, if_expr};
use super::forms::{args_paren, ty};
use super::items::node;
use super::stmts::wait_expr;
use super::template::string_literal;
use crate::keyword::{BUTTON_SETS, is_reserved};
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
        _ if p.at_wait_without_await() => {
            p.wait_without_await();
            node(p, N::AwaitExpr, wait_expr);
        }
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
        Some(T::Dot) => !p.dot_touches_operand(),
        _ => false,
    }
}

/// An expression. It is not a nesting level itself: the brackets, unary
/// operators and `if` expressions in it are, each counted where it opens
/// (depth.rs), which is also every way back in here.
pub(super) fn expr(p: &mut Parser) {
    let start = p.cur_range().0;
    let cp = p.checkpoint();
    or_expr(p);
    if p.at_word("if") {
        conditional(p, start, cp, Conditional::Python);
    } else if p.at(T::Question) || c_conditional_ahead(p) {
        conditional(p, start, cp, Conditional::C);
    }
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

/// A left-associative level: `sub (op sub)*`. Gives the operators it and
/// its operands took outside any bracket, for `??` (coalesce.rs).
fn binary(p: &mut Parser, ops: &[T], words: &[(&str, &str)], sub: fn(&mut Parser) -> Ops) -> Ops {
    let cp = p.checkpoint();
    let mut seen = sub(p);
    loop {
        let at_op = p.kind().is_some_and(|k| ops.contains(&k));
        let word = words.iter().find(|(w, _)| p.at_word(w));
        if (at_op || word.is_some()) && !p.wrap_fits(cp) {
            return seen;
        }
        if at_op {
            p.start_at(cp, N::BinExpr);
            seen.add(p.cur_range());
            p.bump();
        } else if let Some((_, op)) = word {
            p.start_at(cp, N::BinExpr);
            logic_spelling(p, op);
        } else {
            return seen;
        }
        seen = seen.then(sub(p));
        p.finish();
    }
}

pub(super) fn or_expr(p: &mut Parser) {
    binary(p, &[T::PipePipe], &[("or", "||")], and_expr);
}

fn and_expr(p: &mut Parser) -> Ops {
    binary(p, &[T::AmpAmp], &[("and", "&&")], not_expr)
}

fn not_expr(p: &mut Parser) -> Ops {
    let spelled_not = p.at_word("not") && !p.nth_term(1) && starts_operand(p.nth(1), p.nth_text(1));
    if p.at(T::Bang) || spelled_not {
        p.nest(|p| {
            node(p, N::UnaryExpr, |p| {
                if spelled_not {
                    logic_spelling(p, "!");
                } else {
                    p.bump();
                }
                not_expr(p);
            });
        });
    } else {
        cmp_expr(p);
    }
    Ops::default()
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

/// Non-associative: `coal (cmp_op coal)?` or `coal is IDENT`.
fn cmp_expr(p: &mut Parser) {
    let cp = p.checkpoint();
    coal_expr(p);
    if matches!(
        p.kind(),
        Some(T::Lt | T::Le | T::Gt | T::Ge | T::EqEq | T::Neq)
    ) {
        p.start_at(cp, N::BinExpr);
        p.bump();
        p.equals_slip();
        coal_expr(p);
        p.finish();
    } else if p.at_word("is") {
        // `x is .Fire` or `x is Action.Fire`; a bare `x is Fire` is
        // D-BARE-MEMBER, read as `.Fire` (rulings ▸ Twenty-eighth round 1).
        p.start_at(cp, N::IsExpr);
        p.bump();
        if p.at(T::Dot) && !p.dot_touches_operand() {
            p.bump();
            p.name();
        } else {
            let reserved = p.at(T::Ident) && is_reserved(p.text());
            if p.name() {
                if p.dot_touches_operand() {
                    p.bump();
                    p.name();
                } else if !reserved && !p.at(T::Dot) && !p.at(T::LParen) {
                    // Before a spaced dot or a call (`is Action . Fire`,
                    // `is Fire(1)`) a dot written in would not parse, so
                    // the slip is plain D-SYNTAX at that token.
                    p.bare_variant_after_is();
                }
            }
        }
        p.finish();
    }
}

/// `bit (.. bit)?`; the arithmetic operators it holds, none for a range,
/// whose operators `??` does not mix with (coalesce.rs).
pub(super) fn range_expr(p: &mut Parser) -> Ops {
    let cp = p.checkpoint();
    let ops = bit_expr(p);
    // `...` was reported where it was lexed (D-RANGE-SPELLING): read as `..=`.
    if matches!(p.kind(), Some(T::DotDot | T::DotDotEq | T::DotDotDot)) {
        p.start_at(cp, N::BinExpr);
        p.bump();
        bit_expr(p);
        p.finish();
        return Ops::default();
    }
    ops
}

/// `& ^ |`, refusing a mix of them (bitmix.rs).
fn bit_expr(p: &mut Parser) -> Ops {
    super::bitmix::bit_expr(p, shift_expr)
}

fn shift_expr(p: &mut Parser) -> Ops {
    binary(p, &[T::Shl, T::Shr], &[], add_expr)
}

fn add_expr(p: &mut Parser) -> Ops {
    binary(
        p,
        &[
            T::Plus,
            T::Minus,
            T::SatAdd,
            T::SatSub,
            T::WrapAdd,
            T::WrapSub,
        ],
        &[],
        mul_expr,
    )
}

fn mul_expr(p: &mut Parser) -> Ops {
    binary(
        p,
        &[T::Star, T::Slash, T::Percent, T::WrapMul],
        &[],
        cast_expr,
    )
}

fn cast_expr(p: &mut Parser) -> Ops {
    let cp = p.checkpoint();
    unary(p);
    if p.at_word("as") || p.at(T::AsBang) {
        p.start_at(cp, N::CastExpr);
        p.bump();
        ty(p);
        p.finish();
    }
    Ops::default()
}

fn unary(p: &mut Parser) {
    if matches!(p.kind(), Some(T::Minus | T::Tilde)) {
        p.nest(|p| {
            node(p, N::UnaryExpr, |p| {
                p.bump();
                unary(p);
            });
        });
    } else {
        postfix(p);
    }
}

fn postfix(p: &mut Parser) {
    let cp = p.checkpoint();
    // After a button set's bare name, `.start` is the Start button, not the
    // reserved word (rulings ▸ Twenty-third round 3).
    let mut button_set = p.at(T::Ident) && BUTTON_SETS.contains(&p.text());
    if !primary(p) {
        return;
    }
    loop {
        let start_button =
            std::mem::take(&mut button_set) && p.nth_text(1) == "start" && !p.nth_term(1);
        let link = matches!(
            p.kind(),
            Some(T::Dot | T::LBrack | T::LParen | T::QuestionDot)
        );
        if link && !p.wrap_fits(cp) {
            return;
        }
        // A `.` with a space before it starts an implicit member, not a link.
        if p.at(T::Dot) && !p.dot_touches_operand() {
            return;
        }
        let nested = match p.kind() {
            Some(T::Dot) => {
                let map = p.nth_text(1) == "map" && !p.nth_term(1);
                p.start_at(cp, if map { N::MapOf } else { N::FieldExpr });
                p.bump();
                if map || start_button {
                    p.bump();
                } else {
                    p.name();
                }
                true
            }
            // `c ?.up : .down` is a C conditional, recovered by `expr`.
            Some(T::QuestionDot) if c_conditional_ahead(p) => return,
            // `b?.vx`: optional chaining (rulings ▸ Fifty-first round 12).
            Some(T::QuestionDot) => {
                p.start_at(cp, N::OptFieldExpr);
                p.bump();
                p.name();
                true
            }
            Some(T::LBrack) => {
                p.start_at(cp, N::IndexExpr);
                p.nest(|p| {
                    p.bump();
                    expr(p);
                    p.expect(T::RBrack, "`]`");
                })
            }
            Some(T::LParen) => {
                p.start_at(cp, N::CallExpr);
                p.nest(args_paren)
            }
            _ => return,
        };
        p.finish();
        // Too deep: the bracket was not taken, so the chain stops here.
        if !nested {
            return;
        }
    }
}

/// A primary expression; false (after an error) if none starts here, or
/// one would nest too deep.
fn primary(p: &mut Parser) -> bool {
    match p.kind() {
        Some(T::String) => string_literal(p),
        Some(T::Int | T::Hex | T::Bin | T::Fixed | T::Char) => {
            node(p, N::Literal, |p| p.bump());
        }
        Some(T::Ident) => match p.text() {
            "true" | "false" | "none" | "back" => node(p, N::Literal, |p| p.bump()),
            "map" => node(p, N::SceneMap, |p| p.bump()),
            "if" => {
                let in_arm = std::mem::take(&mut p.arm_if);
                return p.nest(|p| if_expr(p, in_arm));
            }
            w if is_reserved(w) => {
                p.misplaced_reserved_word();
            }
            _ => node(p, N::NameRef, |p| p.bump()),
        },
        Some(T::LParen) => {
            return p.nest(|p| {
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
            });
        }
        Some(T::Dot) if !p.dot_touches_operand() => {
            node(p, N::ImplicitMember, |p| {
                p.bump();
                p.name();
            });
        }
        Some(T::LBrack) if p.nth_text(1) == "for" && !p.nth_term(1) => {
            return p.nest(array_rule);
        }
        Some(T::LBrack) => {
            return p.nest(|p| {
                node(p, N::ListExpr, |p| {
                    p.bump();
                    p.comma_list(T::RBrack, false, true, expr);
                    p.expect(T::RBrack, "`]`");
                });
            });
        }
        _ => {
            p.error("an expression");
            return false;
        }
    }
    true
}

/// `[for NAME in A..B: EXPR TERM?]`, at `[`: an array written as a rule
/// (rulings ▸ Thirty-third round 1).
fn array_rule(p: &mut Parser) {
    node(p, N::ArrayRule, |p| {
        p.bump();
        p.bump();
        p.name();
        p.expect_word("in");
        bit_expr(p);
        p.expect(T::DotDot, "`..`");
        super::conditional::claiming_colon(p, |p| {
            bit_expr(p);
        });
        p.expect(T::Colon, "`:`");
        expr(p);
        p.eat_term();
        p.expect(T::RBrack, "`]`");
    });
}
