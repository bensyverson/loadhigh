//! Items: the `start` and `?item` rules.

use ldh_diag::{Code, Diagnostic};

use super::Parser;
use super::assets::{asset, map, size, table};
use super::exprs::expr;
use super::forms::{path, ty};
use super::owner::{owner_body, test_block};
use super::stmts::{block, body};
use crate::keyword::REGISTERS;
use crate::syntax_kind::NodeKind as N;
use crate::token::TokenKind as T;

pub(super) fn source_file(p: &mut Parser) {
    p.term_list(None, |p| {
        p.start_item();
        item(p);
    });
}

fn item(p: &mut Parser) {
    match p.text() {
        "game" => node(p, N::Game, |p| {
            p.bump();
            p.name();
            braced_commas(p, true, manifest_setting);
        }),
        "use" => node(p, N::Use, |p| {
            p.bump();
            path(p);
            if p.eat(T::LBrace) {
                p.comma_list(T::RBrace, true, false, |p| {
                    p.name();
                });
                p.expect(T::RBrace, "`}`");
            }
        }),
        "let" => const_item(p),
        "const" => {
            p.reserved_word();
            const_item(p);
        }
        "var" => node(p, N::Var, |p| {
            p.bump();
            p.name();
            p.expect(T::Colon, "`:`");
            ty(p);
            if p.eat(T::Eq) {
                expr(p);
            }
            p.eat_word("saved");
        }),
        "rng" => node(p, N::Rng, |p| {
            p.bump();
            p.name();
            if p.eat_word("seeded") {
                p.expect(T::Int, "an integer");
            }
        }),
        "enum" => node(p, N::Enum, |p| {
            p.bump();
            p.name();
            braced_commas(p, true, |p| {
                p.name();
            });
        }),
        "union" => node(p, N::Union, |p| {
            p.bump();
            p.name();
            braced_commas(p, true, |p| {
                node(p, N::Variant, |p| {
                    p.name();
                    if p.eat(T::LParen) {
                        params(p, T::RParen, true);
                        p.expect(T::RParen, "`)`");
                    }
                })
            });
        }),
        "struct" if p.at_struct() => {
            p.record_spelling();
            record(p);
        }
        "record" => record(p),
        "protocol" => node(p, N::Protocol, |p| {
            p.bump();
            p.name();
            braced_commas(p, true, |p| {
                node(p, N::ProtoField, |p| {
                    p.eat_word("let");
                    p.name();
                    p.expect(T::Colon, "`:`");
                    ty(p);
                })
            });
        }),
        "table" => table(p),
        "map" => map(p),
        "tileprops" => node(p, N::Tileprops, |p| {
            p.bump();
            p.name();
            braced_commas(p, true, |p| {
                node(p, N::Prop, |p| {
                    p.name();
                    p.expect(T::Colon, "`:`");
                    bracket_names(p);
                })
            });
        }),
        "fn" | "proc" | "task" => callable(p, body),
        "event" => event(p),
        "asm" => asm(p),
        "actor" => actor(p),
        "pool" => node(p, N::Pool, |p| {
            p.bump();
            p.name();
            p.expect(T::Colon, "`:`");
            p.name();
            p.expect(T::LBrack, "`[`");
            // A reserved word there is named, since a name may stand.
            if !p.eat(T::Int) {
                if p.at(T::Ident) {
                    p.name();
                } else {
                    p.error("an integer or a name");
                }
            }
            p.expect(T::RBrack, "`]`");
            p.eat_word("recycle");
        }),
        "scene" => node(p, N::Scene, |p| {
            p.bump();
            p.name();
            if p.eat_word("allow") {
                p.expect_word("tear");
            }
            p.expect(T::LBrace, "`{`");
            owner_body(p);
            p.expect(T::RBrace, "`}`");
        }),
        "start" => node(p, N::StartItem, |p| {
            p.bump();
            p.name();
        }),
        // A top-level pin, `shade #346856 darkgray` (question 993). The
        // color is hex only — a gray already is its shade, so
        // `shade white black` is D-SYNTAX at the color — and the lexer
        // takes 3 to 6 hex digits as one COLOR, so the digit count is read
        // here, where a palette's own colors are the checker's
        // (palette_shape.rs). Which words name grays is the checker's too
        // (D-UNKNOWN-NAME, shade_pins.rs), so any word not reserved
        // stands, as an inline `sfx`'s notes do (D-TONE-NOTE).
        "shade" => node(p, N::Shade, |p| {
            p.bump();
            if p.at(T::Color) && matches!(p.text().len() - 1, 3 | 6) {
                p.bump();
            } else {
                p.error("a hex color of 3 or 6 digits, such as #f80 or #ff8800");
            }
            if p.at(T::Ident) && !crate::keyword::is_reserved(p.text()) {
                p.bump();
            } else {
                p.error("a gray: white, lightgray, darkgray or black");
            }
        }),
        // `canvas pad 128x96 saved` (02 Revision 1541): `canvas` is the
        // keyword here and where a type starts, a name elsewhere; the
        // sides' range is the checker's (D-CANVAS-SIZE).
        "canvas" => node(p, N::Canvas, |p| {
            p.bump();
            p.name();
            size(p);
            p.eat_word("saved");
        }),
        "test" => node(p, N::Test, |p| {
            p.bump();
            p.name();
            p.expect(T::String, "a string");
            if p.eat_word("in") {
                p.name();
            }
            test_block(p);
        }),
        "raster" => node(p, N::Raster, |p| {
            p.bump();
            p.name();
            path(p);
            p.expect(T::LBrace, "`{`");
            p.term_list(Some(T::RBrace), |p| {
                node(p, N::Band, |p| {
                    p.expect_word("lines");
                    p.expect(T::Int, "an integer");
                    p.expect(T::DotDot, "`..`");
                    p.expect(T::Int, "an integer");
                    p.expect(T::Colon, "`:`");
                    expr(p);
                })
            });
            p.expect(T::RBrace, "`}`");
        }),
        _ if asset(p) => {}
        _ => p.error("a declaration"),
    }
}

/// `record IDENT { params }`, at `record` (or at `struct`, already reported).
fn record(p: &mut Parser) {
    node(p, N::Record, |p| {
        p.bump();
        p.name();
        p.expect(T::LBrace, "`{`");
        if !misplaced_first_member(p) {
            params(p, T::RBrace, true);
        }
        p.expect(T::RBrace, "`}`");
    });
}

/// Wraps what `f` parses in a node of `kind`.
pub(super) fn node(p: &mut Parser, kind: N, f: impl FnOnce(&mut Parser)) {
    p.start(kind);
    f(p);
    p.finish();
}

/// `{ m ("," m)* ","? TERM? }`, at least one member.
pub(super) fn braced_commas(p: &mut Parser, min_one: bool, member: impl FnMut(&mut Parser)) {
    p.expect(T::LBrace, "`{`");
    if !misplaced_first_member(p) {
        p.comma_list(T::RBrace, min_one, true, member);
    }
    p.expect(T::RBrace, "`}`");
}

/// Right after a declaration's `{`: a callable declared there is misplaced,
/// as where a member starts in a TERM list (08 ▸ D-CALLABLE-NOT-TOP-LEVEL;
/// [`Parser::term_list`]). Parses it and returns true; the caller expects
/// its `}`.
fn misplaced_first_member(p: &mut Parser) -> bool {
    if !declares_a_callable(p) {
        return false;
    }
    misplaced_callable(p);
    true
}

/// `( IDENT ("," IDENT)* )`.
pub(super) fn paren_names(p: &mut Parser) {
    p.expect(T::LParen, "`(`");
    p.comma_list(T::RParen, true, false, |p| {
        p.name();
    });
    p.expect(T::RParen, "`)`");
}

/// `[ IDENT ("," IDENT)* ]`.
pub(super) fn bracket_names(p: &mut Parser) {
    p.expect(T::LBrack, "`[`");
    p.comma_list(T::RBrack, true, false, |p| {
        p.name();
    });
    p.expect(T::RBrack, "`]`");
}

/// A `game` manifest's setting: a field initializer whose value may also
/// be a count of kibibytes, `rom: 32k` (rulings ▸ Eighty-fifth round 1).
fn manifest_setting(p: &mut Parser) {
    node(p, N::FieldInit, |p| {
        p.name();
        p.expect(T::Colon, "`:`");
        if p.at(T::Kilobytes) {
            node(p, N::Kilobytes, |p| p.bump());
        } else {
            expr(p);
        }
    });
}

fn const_item(p: &mut Parser) {
    node(p, N::Const, |p| {
        p.bump();
        p.name();
        if p.eat(T::Colon) {
            ty(p);
        }
        p.expect(T::Eq, "`=`");
        expr(p);
    });
}

/// `params`: `param ("," param)* ","? TERM?`.
pub(super) fn params(p: &mut Parser, close: T, min_one: bool) {
    node(p, N::Params, |p| {
        p.comma_list(close, min_one, true, |p| {
            node(p, N::Param, |p| {
                p.eat_word("inout");
                p.name();
                p.expect(T::Colon, "`:`");
                ty(p);
                if p.eat(T::Eq) {
                    expr(p);
                }
            })
        });
    });
}

/// `fn`, `proc` or `task`: `KW NAME ( params? ) (-> type)? block`, its
/// block parsed by `block`: [`body`] for an item, which is not a nesting
/// level, or [`block`] for a callable misplaced inside one, which is.
pub(super) fn callable(p: &mut Parser, block: fn(&mut Parser)) {
    let kind = match p.text() {
        "fn" => N::Fn,
        "proc" => N::Proc,
        _ => N::Task,
    };
    node(p, kind, |p| {
        p.bump();
        p.name();
        p.expect(T::LParen, "`(`");
        params(p, T::RParen, false);
        p.expect(T::RParen, "`)`");
        if p.eat(T::Arrow) {
            ty(p);
        }
        block(p);
    });
}

/// `event NAME` or `event NAME ( payload? )`: a signature with no result
/// and no body, each value `name: type`, with no `inout` and no default
/// (rulings ▸ Eighty-first round 4).
fn event(p: &mut Parser) {
    node(p, N::Event, |p| {
        p.bump();
        p.event_name();
        if p.eat(T::LParen) {
            node(p, N::Params, |p| {
                p.comma_list(T::RParen, false, true, |p| {
                    node(p, N::Param, |p| {
                        // `inout` is no reserved word misused as a name
                        // here but a modifier a payload cannot take: one
                        // D-SYNTAX (02 ▸ The event declaration).
                        if p.at_word("inout") {
                            p.error("a name");
                            return;
                        }
                        p.name();
                        p.expect(T::Colon, "`:`");
                        ty(p);
                    })
                });
            });
            p.expect(T::RParen, "`)`");
        }
    });
}

/// `fn`, `proc` or `task` at the current token, then a name on its line.
pub(super) fn declares_a_callable(p: &Parser) -> bool {
    p.at(T::Ident)
        && matches!(p.text(), "fn" | "proc" | "task")
        && p.nth(1) == Some(T::Ident)
        && !crate::keyword::is_reserved(p.nth_text(1))
        && !p.nth_term(1)
}

/// At a member or statement start: `fn`, `proc` or `task` and a name is a
/// misplaced callable, D-CALLABLE-NOT-TOP-LEVEL, parsed whole so the rest
/// of the body still parses; without a name it is the word as a name.
pub(super) fn misplaced_callable(p: &mut Parser) {
    if !declares_a_callable(p) {
        p.misplaced_reserved_word();
        return;
    }
    let next = p.nth_text(1);
    let (start, end) = p.cur_range();
    let kind = p.text();
    let d = Diagnostic::new(
        Code::CallableNotTopLevel,
        p.span(start, end),
        format!("{kind} {next} is declared inside another declaration; fn, proc and task are top level only"),
    )
    .with_remedy("move it out, and pass the actor or values it needs as parameters");
    p.coded(d);
    callable(p, block);
}

fn asm(p: &mut Parser) {
    node(p, N::AsmItem, |p| {
        p.bump();
        p.expect_any_word(&["fn", "proc"], "fn or proc");
        p.name();
        p.expect(T::LParen, "`(`");
        if !p.at(T::RParen) {
            node(p, N::AsmParams, |p| {
                p.comma_list(T::RParen, true, false, |p| {
                    node(p, N::AsmParam, |p| {
                        p.name();
                        p.expect(T::Colon, "`:`");
                        ty(p);
                        p.expect_word("in");
                        register(p);
                    })
                });
            });
        }
        p.expect(T::RParen, "`)`");
        if p.eat(T::Arrow) {
            ty(p);
            p.expect_word("in");
            register(p);
        }
        while p.at_any_word(&["reads", "writes", "cycles"]) {
            node(p, N::Effect, |p| {
                let word = p.text();
                p.bump();
                if word == "cycles" {
                    p.expect(T::Le, "`<=`");
                    p.expect(T::Int, "an integer");
                } else {
                    p.expect(T::LBrack, "`[`");
                    p.comma_list(T::RBrack, true, false, path);
                    p.expect(T::RBrack, "`]`");
                }
            });
        }
        p.expect(T::LBrace, "`{`");
        p.expect_word("model");
        body(p);
        p.eat_term();
        if !p.at(T::Ident) {
            p.error("a target name and its raw body");
        }
        while p.at(T::Ident) {
            node(p, N::AsmBody, |p| {
                p.name();
                p.expect(T::RawString, "a raw string");
                p.eat_term();
            });
        }
        p.expect(T::RBrace, "`}`");
    });
}

fn register(p: &mut Parser) {
    p.expect_any_word(REGISTERS, "a register");
}

fn actor(p: &mut Parser) {
    node(p, N::Actor, |p| {
        p.bump();
        p.name();
        if p.at(T::Colon) {
            node(p, N::Conforms, |p| {
                p.bump();
                p.name();
                while p.eat(T::Comma) {
                    p.name();
                }
            });
        }
        size(p);
        if p.eat_word("hitbox") {
            size(p);
            if p.eat_word("at") {
                p.expect(T::LParen, "`(`");
                p.expect(T::Int, "an integer");
                p.expect(T::Comma, "`,`");
                p.expect(T::Int, "an integer");
                p.expect(T::RParen, "`)`");
            }
        }
        if p.eat_word("sprite") {
            p.name();
        }
        p.expect(T::LBrace, "`{`");
        owner_body(p);
        p.expect(T::RBrace, "`}`");
    });
}
