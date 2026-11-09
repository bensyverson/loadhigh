//! Statements: ldh.lark's `block`, `?stmt` and `wait_expr` rules, with the
//! D-ELSE-ON-NEW-LINE recovery for `else` and `with`.

use super::Parser;
use super::exprs::{at_expr_start, expr, rhs, spawn_tail};
use super::forms::{args_paren, pattern, place, ty};
use super::items::{misplaced_callable, node};
use super::owner::button;
use crate::keyword::is_reserved;
use crate::syntax_kind::NodeKind as N;
use crate::token::TokenKind as T;

/// `{ (stmt (TERM stmt)*)? TERM? }`.
pub(super) fn block(p: &mut Parser) {
    node(p, N::Block, |p| {
        if !p.expect(T::LBrace, "`{`") {
            return;
        }
        p.term_list(Some(T::RBrace), stmt);
        p.expect(T::RBrace, "`}`");
    });
}

/// `else` after a block: on the same line, or, joined by recovery, at the
/// start of the next (D-ELSE-ON-NEW-LINE).
fn eat_joined(p: &mut Parser, word: &str) -> bool {
    if p.nth_text(0) == word && p.after_brace_line() {
        p.else_on_new_line();
    }
    p.eat_word(word)
}

pub(super) fn stmt(p: &mut Parser) {
    let word = if p.at(T::Ident) { p.text() } else { "" };
    match word {
        "let" => node(p, N::LetStmt, |p| {
            p.bump();
            pattern(p);
            if p.eat(T::Colon) {
                ty(p);
            }
            p.expect(T::Eq, "`=`");
            rhs(p);
            if p.eat_word("else") {
                block(p);
            }
        }),
        "var" => node(p, N::VarStmt, |p| {
            p.bump();
            p.name();
            if p.eat(T::Colon) {
                ty(p);
            }
            p.expect(T::Eq, "`=`");
            rhs(p);
        }),
        "if" if p.nth_text(1) == "let" && !p.nth_term(1) => node(p, N::IfLet, |p| {
            p.bump();
            p.bump();
            pattern(p);
            p.expect(T::Eq, "`=`");
            if p.at_word("spawn") {
                node(p, N::SpawnExpr, spawn_tail);
            } else {
                expr(p);
            }
            block(p);
            if eat_joined(p, "else") {
                block(p);
            }
        }),
        "if" => node(p, N::IfStmt, |p| {
            p.bump();
            expr(p);
            block(p);
            while eat_joined(p, "else") {
                if p.eat_word("if") {
                    expr(p);
                    block(p);
                } else {
                    block(p);
                    break;
                }
            }
        }),
        "match" => node(p, N::MatchStmt, |p| {
            p.bump();
            expr(p);
            p.expect(T::LBrace, "`{`");
            loop {
                while p.eat_term() || p.eat(T::Comma) {}
                if p.at(T::RBrace) || p.at_eof() {
                    break;
                }
                let start = p.mark();
                node(p, N::Arm, |p| {
                    pattern(p);
                    if p.eat_word("if") {
                        expr(p);
                    }
                    p.expect(T::FatArrow, "`=>`");
                    if p.at(T::LBrace) {
                        block(p);
                    } else {
                        expr(p);
                    }
                });
                if !p.at_term() && !p.at(T::Comma) && !p.at(T::RBrace) && !p.at_eof() {
                    p.error("a new line, `,` or `}`");
                }
                p.recover(start, Some(T::RBrace));
            }
            p.expect(T::RBrace, "`}`");
        }),
        "while" => node(p, N::WhileStmt, |p| {
            p.bump();
            expr(p);
            if p.eat_word("max") {
                expr(p);
            }
            block(p);
        }),
        "loop" => keyword_block(p, N::LoopStmt),
        "repeat" => node(p, N::RepeatStmt, |p| {
            p.bump();
            expr(p);
            block(p);
        }),
        "for" => node(p, N::ForStmt, |p| {
            p.bump();
            pattern(p);
            p.expect_word("in");
            expr(p);
            block(p);
        }),
        "break" => word_only(p, N::BreakStmt),
        "continue" => word_only(p, N::ContinueStmt),
        "yield" => word_only(p, N::YieldStmt),
        "return" => optional_expr(p, N::ReturnStmt),
        "kill" => optional_expr(p, N::KillStmt),
        "spawn" => node(p, N::SpawnStmt, |p| {
            spawn_tail(p);
            if p.eat_word("else") {
                block(p);
            }
        }),
        "goto" => node(p, N::GotoStmt, |p| {
            p.bump();
            p.name();
            p.eat_word("seamless");
        }),
        "emit" => node(p, N::EmitStmt, |p| {
            p.bump();
            p.name();
            if p.at(T::LParen) {
                args_paren(p);
            }
        }),
        "play" => node(p, N::PlayStmt, |p| {
            p.bump();
            p.name();
        }),
        "music" => node(p, N::MusicStmt, |p| {
            p.bump();
            if !p.eat_word("stop") && !p.eat_word("pause") {
                p.name();
            }
        }),
        "anim" => node(p, N::AnimStmt, |p| {
            p.bump();
            if !p.eat_word("none") {
                p.name();
            }
        }),
        "text" => node(p, N::TextStmt, |p| {
            p.bump();
            expr(p);
            p.expect_word("at");
            p.expect(T::LParen, "`(`");
            expr(p);
            p.expect(T::Comma, "`,`");
            expr(p);
            p.expect(T::RParen, "`)`");
            if p.eat_word("on") {
                p.expect_any_word(&["bg", "fixed"], "bg or fixed");
            }
            if p.eat_word("font") {
                p.name();
            }
            speed(p);
        }),
        "await" => node(p, N::AwaitStmt, |p| {
            p.bump();
            wait_expr(p);
        }),
        "wait" => node(p, N::WaitStmt, |p| {
            p.bump();
            if p.eat_word("until") {
                expr(p);
            } else if p.at_any_word(&["press", "release"]) {
                p.bump();
                button(p);
            } else {
                expr(p);
            }
        }),
        "race" => race_or_par(p, N::RaceStmt),
        "par" => race_or_par(p, N::ParStmt),
        "suspend" => node(p, N::SuspendStmt, |p| {
            p.bump();
            if !p.eat_word("others") {
                p.name();
                while p.eat(T::Comma) {
                    p.name();
                }
            }
            block(p);
        }),
        "cut" => node(p, N::CutStmt, |p| {
            p.bump();
            if p.eat_word("fade") {
                p.expect(T::Int, "an integer");
            }
            block(p);
        }),
        "allow" => node(p, N::AllowStmt, |p| {
            p.bump();
            p.expect_word("tear");
            block(p);
        }),
        "fn" | "proc" | "task" => misplaced_callable(p),
        w if is_reserved(w) => {
            p.reserved_word();
            p.bump();
            p.error("a statement");
        }
        _ if p.at(T::Ident) => place_stmt(p),
        _ => p.error("a statement"),
    }
}

fn keyword_block(p: &mut Parser, kind: N) {
    node(p, kind, |p| {
        p.bump();
        block(p);
    });
}

fn word_only(p: &mut Parser, kind: N) {
    node(p, kind, |p| p.bump());
}

fn optional_expr(p: &mut Parser, kind: N) {
    node(p, kind, |p| {
        p.bump();
        if at_expr_start(p) {
            expr(p);
        }
    });
}

fn race_or_par(p: &mut Parser, kind: N) {
    node(p, kind, |p| {
        p.bump();
        block(p);
        if !eat_joined(p, "with") {
            p.error("with");
        }
        block(p);
        while eat_joined(p, "with") {
            block(p);
        }
        if p.eat_word("finally") {
            block(p);
        }
    });
}

/// The speed clause, `speed (max | expr)`, if present.
pub(super) fn speed(p: &mut Parser) {
    if p.at_word("speed") {
        node(p, N::Speed, |p| {
            p.bump();
            if !p.eat_word("max") {
                expr(p);
            }
        });
    }
}

/// An assignment or a call statement, both starting with a place.
fn place_stmt(p: &mut Parser) {
    let cp = p.checkpoint();
    place(p);
    if p.at(T::LParen) {
        p.start_at(cp, N::CallStmt);
        args_paren(p);
        p.finish();
        return;
    }
    p.start_at(cp, N::Assign);
    let assign_op = matches!(
        p.kind(),
        Some(
            T::Eq
                | T::PlusEq
                | T::MinusEq
                | T::StarEq
                | T::SlashEq
                | T::PercentEq
                | T::AmpEq
                | T::PipeEq
                | T::CaretEq
                | T::ShlEq
                | T::ShrEq
                | T::SatAddEq
                | T::SatSubEq
        )
    );
    if assign_op {
        p.bump();
        rhs(p);
    } else {
        p.error("`(` or an assignment operator");
    }
    p.finish();
}

/// ldh.lark's `wait_expr`, after `await`.
pub(super) fn wait_expr(p: &mut Parser) {
    node(p, N::WaitExpr, |p| match p.text() {
        "say" => {
            p.bump();
            expr(p);
            speed(p);
        }
        "fade" if p.at(T::Ident) => {
            p.bump();
            p.expect_any_word(&["in", "out"], "in or out");
            expr(p);
        }
        "menu" => {
            p.bump();
            node(p, N::MenuSrc, |p| {
                if p.eat_word("targets") {
                    expr(p);
                } else if p.expect(T::LBrack, "`[` or targets") {
                    p.comma_list(T::RBrack, true, true, expr);
                    p.expect(T::RBrack, "`]`");
                }
            });
            menu_opts(p);
        }
        "dialog" if p.at(T::Ident) => {
            p.bump();
            expr(p);
            if p.eat_word("choice") {
                expr(p);
            }
        }
        _ => {
            if p.at(T::Ident) && is_reserved(p.text()) {
                p.reserved_word();
            }
            place(p);
            args_paren(p);
        }
    });
}

fn menu_opts(p: &mut Parser) {
    while p.at_any_word(&["at", "wrap", "axis", "disabled", "cursor", "start"]) {
        node(p, N::MenuOpt, |p| {
            let word = p.text();
            p.bump();
            match word {
                "at" => {
                    p.expect(T::LParen, "`(`");
                    expr(p);
                    p.expect(T::Comma, "`,`");
                    expr(p);
                    p.expect(T::RParen, "`)`");
                }
                "axis" => {
                    p.expect_any_word(&["horizontal", "vertical"], "horizontal or vertical");
                }
                "disabled" => {
                    p.expect(T::LBrack, "`[`");
                    p.comma_list(T::RBrack, true, false, expr);
                    p.expect(T::RBrack, "`]`");
                }
                "cursor" => {
                    p.name();
                }
                "start" => expr(p),
                _ => {}
            }
        });
    }
}
