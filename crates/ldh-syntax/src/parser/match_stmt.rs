//! The match statement: ldh.lark's `match_stmt`, `_arm_sep` and `arm`.

use super::Parser;
use super::exprs::expr;
use super::forms::pattern;
use super::items::node;
use super::stmts::block;
use crate::syntax_kind::NodeKind as N;
use crate::token::TokenKind as T;

/// `"match" expr "{" (arm (_arm_sep arm)*)? _arm_sep? "}"`, at `match`.
pub(super) fn match_stmt(p: &mut Parser) {
    node(p, N::MatchStmt, |p| {
        p.bump();
        expr(p);
        p.expect(T::LBrace, "`{`");
        let mut after_arm = false;
        loop {
            arm_separators(p, after_arm);
            if p.at(T::RBrace) || p.at_eof() {
                break;
            }
            after_arm = true;
            let start = p.mark();
            node(p, N::Arm, |p| {
                pattern(p);
                if p.eat_word("if") {
                    expr(p);
                }
                p.expect(T::FatArrow, "`=>`");
                if p.at(T::LBrace) {
                    block(p);
                } else if p.at(T::Ident) && crate::keyword::starts_statement_only(p.nth_text(0)) {
                    p.statement_in_arm();
                } else {
                    p.arm_if = p.at_word("if");
                    expr(p);
                    p.arm_if = false;
                }
            });
            if !p.at_term() && !p.at(T::Comma) && !p.at(T::RBrace) && !p.at_eof() {
                p.error("a new line, `,` or `}`");
            }
            p.recover(start, Some(T::RBrace));
        }
        p.expect(T::RBrace, "`}`");
    });
}

/// The separators before a match arm or the closing `}`: ldh.lark's
/// `(arm (_arm_sep arm)*)? _arm_sep? "}"` allows one after an arm, or one
/// alone before `}`, so any other is reported (once per run) and skipped.
fn arm_separators(p: &mut Parser, after_arm: bool) {
    let mut seen = false;
    let mut reported = false;
    loop {
        let comma = p.at(T::Comma);
        if !comma && !p.at_term() {
            return;
        }
        let closes = if comma {
            p.nth(1) == Some(T::RBrace) && !p.nth_term(1)
        } else {
            p.nth(0) == Some(T::RBrace)
        };
        if !seen && (after_arm || closes) {
            seen = true;
        } else if !reported {
            reported = true;
            p.stray("an arm or `}`");
        }
        if comma {
            p.bump();
        } else {
            p.eat_term();
        }
    }
}
