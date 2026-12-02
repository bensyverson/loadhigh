//! Tables, maps and the asset items: the `table`, `map` and `?asset`
//! rules.

use super::Parser;
use super::forms::{args_paren, path, ty};
use super::items::{braced_commas, bracket_names, node, paren_names};
use crate::syntax_kind::NodeKind as N;
use crate::token::TokenKind as T;

pub(super) fn table(p: &mut Parser) {
    node(p, N::Table, |p| {
        p.bump();
        p.name();
        p.expect(T::Colon, "`:`");
        ty(p);
        paren_names(p);
        p.expect(T::LBrace, "`{`");
        p.term_list(Some(T::RBrace), |p| {
            node(p, N::Row, |p| {
                if p.at(T::Ident) && p.nth(1) == Some(T::Colon) && !p.nth_term(1) {
                    p.name();
                    p.bump();
                }
                if !at_cell(p) {
                    p.error("a cell");
                }
                while at_cell(p) {
                    cell(p);
                }
            })
        });
        p.expect(T::RBrace, "`}`");
    });
}

fn at_cell(p: &Parser) -> bool {
    // `.left`: a member, typed by its column (rulings ▸ Twenty-ninth round
    // 1); a dot touching the cell before it is a field access, never a cell.
    if p.at(T::Dot) {
        return !p.dot_touches_operand();
    }
    matches!(
        p.kind(),
        Some(
            T::Int
                | T::Hex
                | T::Bin
                | T::Fixed
                | T::String
                | T::Char
                | T::Minus
                | T::LParen
                | T::Ident
                | T::Size
        )
    )
}

fn cell(p: &mut Parser) {
    // No SIZE goes where a cell does, so `8x8` there reads as INT `8`
    // and IDENT `x8`: two cells in a row.
    if p.at(T::Size) {
        let digits = p.text().bytes().take_while(u8::is_ascii_digit).count();
        p.split_current(digits, T::Int, T::Ident);
    }
    node(p, N::Cell, |p| match p.kind() {
        Some(T::Minus) => {
            p.bump();
            if !p.eat(T::Int) && !p.eat(T::Fixed) {
                p.error("a number");
            }
        }
        Some(T::LParen) => {
            p.bump();
            p.comma_list(T::RParen, true, false, cell);
            p.expect(T::RParen, "`)`");
        }
        // A string cell is a template, its holes parsed (rulings ▸
        // Eighty-eighth round 8, question 522).
        Some(T::String) => super::template::string_literal(p),
        Some(T::Ident) if matches!(p.text(), "true" | "false" | "none" | "back") => p.bump(),
        Some(T::Ident) => path(p),
        Some(T::Dot) => node(p, N::ImplicitMember, |p| {
            p.bump();
            p.name();
        }),
        _ => p.bump(),
    });
}

pub(super) fn map(p: &mut Parser) {
    node(p, N::Map, |p| {
        p.bump();
        p.name();
        while p.at_any_word(&["cell", "bank", "tiles", "edits", "ram", "double"]) {
            node(p, N::MapOpt, |p| {
                let word = p.text();
                p.bump();
                match word {
                    "cell" | "edits" => {
                        p.expect(T::Int, "an integer");
                    }
                    "bank" | "tiles" => {
                        p.name();
                    }
                    _ => {}
                }
            });
        }
        p.expect_word("legend");
        braced_commas(p, true, |p| {
            node(p, N::LegendEntry, |p| {
                p.expect(T::Char, "a character literal");
                p.expect(T::Colon, "`:`");
                // The tile kind is optional before `spawn` and `point`; the
                // checker refuses an entry without one (D-LEGEND-NO-TILE).
                if !p.at_word("spawn") && !p.at_word("point") {
                    p.name();
                }
                if p.eat_word("point") {
                    p.name();
                    return;
                }
                if p.eat_word("spawn") {
                    p.name();
                    if p.at(T::LParen) {
                        args_paren(p);
                    }
                    if p.eat_word("in") {
                        p.name();
                    }
                }
            })
        });
        p.expect(T::RawString, "a raw string");
    });
}

/// The asset items; false if the current word starts none.
pub(super) fn asset(p: &mut Parser) -> bool {
    let kind = match p.text() {
        "sprite" => N::Sprite,
        "tiles" => N::Tiles,
        "animtiles" => N::Animtiles,
        "picture" => N::Picture,
        "font" => N::Font,
        "sfx" => N::Sfx,
        "song" => N::Song,
        "palette" => N::Palette,
        "tilepal" => N::Tilepal,
        _ => return false,
    };
    node(p, kind, |p| {
        p.bump();
        match kind {
            N::Sprite => sprite(p),
            N::Tiles => {
                p.name();
                from_clause(p);
                paren_names(p);
            }
            N::Animtiles => {
                p.name();
                animframes(p);
                loop {
                    let wrapped = p.at_term() && p.nth(0) == Some(T::LParen);
                    if wrapped {
                        p.eat_term();
                    }
                    if !p.at(T::LParen) {
                        break;
                    }
                    animframes(p);
                }
                if p.nth_text(0) == "every" {
                    p.eat_term();
                }
                p.expect_word("every");
                p.expect(T::Int, "an integer");
            }
            N::Picture => {
                p.name();
                size(p);
                p.expect_word("from");
                p.expect(T::String, "a string");
            }
            N::Font => {
                p.name();
                p.expect_any_word(&["fixed", "variable"], "fixed or variable");
                from_clause(p);
            }
            N::Sfx => {
                p.name();
                if p.eat(T::Colon) {
                    sfx_tone(p);
                    return;
                }
                while p.at(T::Ident) && !p.at_word("from") {
                    p.name();
                }
                from_clause(p);
            }
            N::Song => {
                p.name();
                from_clause(p);
            }
            N::Palette => {
                p.name();
                p.expect(T::LParen, "`(`");
                p.comma_list(T::RParen, true, false, |p| {
                    if !p.eat(T::Color) {
                        p.name();
                    }
                });
                p.expect(T::RParen, "`)`");
            }
            _ => {
                p.name();
                p.name();
                while p.eat(T::Comma) {
                    p.name();
                    p.name();
                }
            }
        }
    });
    true
}

/// `tone NOTE (to NOTE)? for INT`, after an inline `sfx`'s `:` (rulings ▸
/// Ninety-fourth round 5): a note is any word not reserved, which the
/// checker reads (D-TONE-NOTE).
fn sfx_tone(p: &mut Parser) {
    node(p, N::SfxTone, |p| {
        p.expect_word("tone");
        note(p);
        if p.eat_word("to") {
            note(p);
        }
        p.expect_word("for");
        p.expect(T::Int, "an integer");
    });
}

fn note(p: &mut Parser) {
    if p.at(T::Ident) && !crate::keyword::is_reserved(p.text()) {
        p.bump();
    } else {
        p.error("a note such as E6");
    }
}

fn from_clause(p: &mut Parser) {
    if p.eat_word("from") {
        p.expect(T::String, "a string");
    }
}

/// A SIZE: `16x16`, or `0x16`, which lexes as hex.
pub(super) fn size(p: &mut Parser) {
    let hex_size = p.at(T::Hex) && p.text()[2..].bytes().all(|b| b.is_ascii_digit());
    if p.at(T::Size) || hex_size {
        p.bump();
    } else {
        p.error("a size such as 16x16");
    }
}

fn sprite(p: &mut Parser) {
    p.name();
    size(p);
    if p.eat_word("from") {
        p.expect(T::String, "a string");
        while p.at(T::Ident) && p.nth(1) == Some(T::String) && !p.nth_term(1) {
            node(p, N::SpriteOverride, |p| {
                p.name();
                p.bump();
            });
        }
    }
    paren_names(p);
    // Parts follow the frame list, each on its line or the line before's: the
    // first names no sheet, every later one names its own (the
    // first_part and later_part rules).
    let mut first = true;
    while p.at_word("part") || eat_break_before(p, "part") {
        node(p, N::SpritePart, |p| {
            p.bump();
            p.name();
            if !first {
                p.expect_word("from");
                p.expect(T::String, "a string");
            }
            paren_names(p);
            while p.at_word("shift") || eat_break_before(p, "shift") {
                part_shift(p);
            }
        });
        first = false;
    }
    if p.eat(T::LBrace) {
        node(p, N::Anims, |p| {
            p.term_list(Some(T::RBrace), |p| {
                node(p, N::AnimDef, |p| {
                    p.name();
                    p.expect(T::Colon, "`:`");
                    bracket_names(p);
                    if p.eat_word("every") {
                        p.expect(T::Int, "an integer");
                    }
                })
            });
        });
        p.expect(T::RBrace, "`}`");
    }
}

/// `shift who.froggy (sing: (0, -5), change: (0, -3)) except (shades)`,
/// after a later part's variants (04 §7 ▸ Sprite parts, shifts): the first
/// part's variant that keys it, a pixel offset per frame, and the variants of
/// the part it leaves where they are.
fn part_shift(p: &mut Parser) {
    node(p, N::PartShift, |p| {
        p.bump();
        p.name();
        p.expect(T::Dot, "`.`");
        p.name();
        p.expect(T::LParen, "`(`");
        p.comma_list(T::RParen, true, false, shift_entry);
        p.expect(T::RParen, "`)`");
        if p.eat_word("except") {
            paren_names(p);
        }
    });
}

/// `sing: (0, -5)`: a frame and its offset.
fn shift_entry(p: &mut Parser) {
    node(p, N::ShiftEntry, |p| {
        p.name();
        p.expect(T::Colon, "`:`");
        p.expect(T::LParen, "`(`");
        signed_int(p);
        p.expect(T::Comma, "`,`");
        signed_int(p);
        p.expect(T::RParen, "`)`");
    });
}

fn signed_int(p: &mut Parser) {
    p.eat(T::Minus);
    p.expect(T::Int, "an integer");
}

/// Drops the TERM before the current token when it comes from line breaks
/// alone (no `;`) and the next line starts with `word`: the newline rule's
/// one look ahead, after a sprite's frame list or a part, for the next
/// `part`, and after a part's variants or shift, for a `shift` (02 ▸ Lexical
/// rules).
fn eat_break_before(p: &mut Parser, word: &str) -> bool {
    if !p.at_term() || p.nth(0) != Some(T::Ident) || p.nth_text(0) != word {
        return false;
    }
    let (prev, end) = (p.sig[p.pos - 1], p.sig[p.pos]);
    if p.tokens[prev + 1..end].iter().any(|t| t.kind == T::Semi) {
        return false;
    }
    p.term_used = true;
    true
}

/// `( IDENT ("," IDENT)+ )`: two or more frames.
fn animframes(p: &mut Parser) {
    node(p, N::Animframes, |p| {
        p.expect(T::LParen, "`(`");
        p.name();
        if !p.at(T::Comma) {
            p.error("`,` and a second frame");
        }
        while p.eat(T::Comma) {
            p.name();
        }
        p.expect(T::RParen, "`)`");
    });
}
