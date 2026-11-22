//! Owner bodies and test blocks: the `owner_body`, `?scene_decl`,
//! `handler`, `test_block` and `test_stmt` rules.

use super::Parser;
use super::exprs::expr;
use super::forms::{place, ty};
use super::items::node;
use super::stmts::{body, stmt};
use crate::keyword::{BUTTONS, KeywordContext, STATEMENT_WORDS};
use crate::syntax_kind::NodeKind as N;
use crate::token::TokenKind as T;

/// The members of an actor or scene, up to (not eating) its `}`.
pub(super) fn owner_body(p: &mut Parser) {
    node(p, N::OwnerBody, |p| p.term_list(Some(T::RBrace), member));
}

fn member(p: &mut Parser) {
    match p.text() {
        "map" => node(p, N::MapDecl, |p| {
            p.bump();
            p.name();
            if p.eat(T::LBrack) {
                expr(p);
                p.expect(T::RBrack, "`]`");
            }
        }),
        "hud" | "messages" if !scene_decl_goes_on(p) => {
            p.misplaced_reserved_word();
        }
        // `overlay` after either edge and more than once, so that ldh-check
        // refuses a bottom HUD's and a second by name (rulings ▸
        // Eighty-ninth round 1, question 570).
        "hud" => node(p, N::HudDecl, |p| {
            p.bump();
            p.expect_any_word(&["top", "bottom"], "top or bottom");
            p.expect(T::Int, "an integer");
            while p.at_word("overlay") {
                node(p, N::HudOverlay, |p| {
                    p.bump();
                    p.expect(T::Int, "an integer");
                    if p.eat(T::DotDot) {
                        p.expect(T::Int, "an integer");
                    }
                });
            }
        }),
        "messages" => node(p, N::MessagesDecl, |p| {
            p.bump();
            p.expect_word("rows");
            p.expect(T::Int, "an integer");
            p.expect_word("at");
            p.expect_word("row");
            p.expect(T::Int, "an integer");
            if p.eat_word("font") {
                p.name();
            }
        }),
        // Contextual, and the keyword wins where a member starts, so
        // `sprites = 3` here is D-KEYWORD-AS-NAME (rulings ▸ Thirty-first
        // round).
        "sprites" if p.at(T::Ident) => node(p, N::SpritesDecl, |p| {
            p.bump_keyword(KeywordContext::Statement);
            p.expect_word("cycle");
            if p.eat_word("keep") {
                p.name();
                while p.eat(T::Comma) {
                    p.name();
                }
            }
        }),
        // Contextual as `sprites` is (rulings ▸ Thirty-fifth round 1).
        "voices" if p.at(T::Ident) => node(p, N::VoicesDecl, |p| {
            p.bump_keyword(KeywordContext::Statement);
            if p.eat_word("all") {
                return;
            }
            p.name();
            while p.eat(T::Comma) {
                p.name();
            }
        }),
        // Reserved, so a `raster` that does not go on as a setting stays
        // D-RESERVED-NAME, as `hud` does (rulings ▸ Twenty-sixth round 2).
        "raster" if scene_decl_goes_on(p) => node(p, N::RasterDecl, |p| {
            p.bump();
            p.name();
        }),
        "on" | "every" | "when" => handler(p),
        // `anim` and `allow` begin statements, so here they are never a
        // field's name (rulings ▸ Twenty-third round 2).
        w if p.at(T::Ident)
            && p.nth(1) == Some(T::Colon)
            && !p.nth_term(1)
            && !STATEMENT_WORDS.contains(&w) =>
        {
            node(p, N::Field, |p| {
                p.name();
                p.bump();
                ty(p);
                if p.eat(T::Eq) {
                    expr(p);
                }
            })
        }
        _ => stmt(p),
    }
}

/// After `hud` or `messages` where a member starts: a word or a number on
/// the same line makes it a declaration (a malformed one is D-SYNTAX
/// there, as after a contextual keyword); anything else means the word was
/// written as a name.
fn scene_decl_goes_on(p: &Parser) -> bool {
    let next = p.nth_text(1).chars().next();
    !p.nth_term(1) && next.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn handler(p: &mut Parser) {
    node(p, N::Handler, |p| {
        node(p, N::Trigger, |p| {
            let word = p.text();
            p.bump();
            match word {
                "on" => {
                    if p.at_any_word(&["press", "release"]) {
                        p.bump();
                        button(p);
                    } else if p.eat_word("hit") {
                        p.name();
                        if p.eat_word("as") {
                            p.name();
                        }
                    } else {
                        p.name();
                        if p.eat(T::LParen) {
                            p.comma_list(T::RParen, true, false, |p| {
                                p.name();
                            });
                            p.expect(T::RParen, "`)`");
                        }
                    }
                }
                "every" => {
                    if !p.eat(T::Int) {
                        p.expect_word("frame");
                    }
                }
                _ => expr(p),
            }
        });
        if p.eat_word("when") {
            expr(p);
        }
        body(p);
    });
}

pub(super) fn button(p: &mut Parser) {
    p.expect_any_word(BUTTONS, "a button");
}

/// `{ (tstmt (TERM tstmt)*)? TERM? }`: statements and the test statements.
pub(super) fn test_block(p: &mut Parser) {
    p.set_in_test(true);
    node(p, N::TestBlock, |p| {
        p.expect(T::LBrace, "`{`");
        p.term_list(Some(T::RBrace), |p| {
            if !test_stmt(p) {
                stmt(p);
            }
        });
        p.expect(T::RBrace, "`}`");
    });
    p.set_in_test(false);
}

/// A test statement, or false if the current word starts none.
fn test_stmt(p: &mut Parser) -> bool {
    let word = p.text();
    let known = [
        "press",
        "hold",
        "release",
        "tick",
        "expect",
        "screen",
        "set",
        "seed",
        "sav",
        "power_cycle",
    ];
    let slip = p.at_sav_spelling();
    if !p.at(T::Ident) || !(known.contains(&word) || slip) {
        return false;
    }
    if slip {
        p.sav_spelling();
    }
    node(p, N::TestStmt, |p| {
        p.bump_keyword(KeywordContext::Statement);
        match word {
            "press" => {
                button(p);
                while p.eat(T::Comma) {
                    button(p);
                }
            }
            "hold" => {
                button(p);
                if p.eat_word("for") {
                    expr(p);
                } else if p.expect_word("until") {
                    expr(p);
                    p.expect_word("within");
                    expr(p);
                }
            }
            "release" => button(p),
            "tick" => expr(p),
            "expect" => {
                if p.eat_word("within") {
                    super::conditional::claiming_colon(p, expr);
                    p.expect(T::Colon, "`:`");
                }
                expr(p);
            }
            "screen" => {
                p.expect(T::String, "a string");
                if p.eat_word("masking") {
                    loop {
                        if !p.eat_word("hud") {
                            p.name();
                        }
                        if !p.eat(T::Comma) {
                            break;
                        }
                    }
                }
            }
            "set" => {
                place(p);
                p.expect(T::Eq, "`=`");
                expr(p);
            }
            "seed" => {
                p.expect(T::Int, "an integer");
            }
            "sav" | "sram" => {
                p.expect(T::String, "a string");
            }
            _ => {}
        }
    });
    true
}
