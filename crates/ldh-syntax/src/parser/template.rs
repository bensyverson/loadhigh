//! A string literal that stands as an expression, with its holes parsed
//! into the tree (rulings ▸ Forty-second round 5; 03 ▸ Templates: a hole
//! is an expression). The lexer keeps a string one token; here a literal
//! with braces is split into quotes, text and `Hole` nodes, and each hole's
//! expression is parsed by the ordinary expression parser over the hole's
//! own tokens, placed by their bytes in the file.
//!
//! A string elsewhere (an asset's file, a test's name, a pattern) is no
//! template and stays one token; a table cell's is one (question 522). So
//! does a string that did not lex: its lex error is its one error.
//!
//! **Recovery.** A malformed hole is a syntax error at the hole, and the
//! hole's own brackets contain it: after the error the parser skips to the
//! hole's end and leaves panic mode as it found it, so the rest of the
//! string and the statement around it parse as before.

use super::Parser;
use super::exprs::expr;
use crate::error::{found_text, unexpected};
use crate::lexer::lex;
use crate::syntax_kind::NodeKind as N;
use crate::template::{Piece, pieces};
use crate::token::{LexError, Token, TokenKind as T};

/// What a hole's format may hold, after its `:`: `.` since question 789
/// (`{x:.1}`).
fn format_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'_' | b'+' | b'.')
}

/// The string literal at the current token.
pub(super) fn string_literal(p: &mut Parser) {
    let (start, end) = p.cur_range();
    let lexed_cleanly = !p.reported_at(start);
    let parts = if lexed_cleanly {
        pieces(p.src, start + 1, end - 1)
    } else {
        Vec::new()
    };
    if parts.iter().all(|x| matches!(x, Piece::Text(..))) {
        super::items::node(p, N::Literal, |p| p.bump());
        return;
    }
    p.start(N::Literal);
    p.builder.token(token(T::Quote, start, start + 1));
    for piece in parts {
        match piece {
            Piece::Text(s, e) => p.builder.token(token(T::StringText, s, e)),
            Piece::Stray(at) => {
                p.error_at(at, at + 1, "text, or `\\}` for a literal brace");
                p.start(N::Error);
                p.builder.token(token(T::RBrace, at, at + 1));
                p.finish();
            }
            Piece::Unclosed { open, end } => {
                p.error_at(
                    open,
                    open + 1,
                    "a `}` closing the hole, or `\\{` for a literal brace",
                );
                p.start(N::Hole);
                p.builder.token(token(T::LBrace, open, open + 1));
                if open + 1 < end {
                    p.start(N::Error);
                    p.builder.token(token(T::StringText, open + 1, end));
                    p.finish();
                }
                p.finish();
            }
            Piece::Hole { open, colon, close } => hole(p, open, colon, close),
        }
    }
    p.builder.token(token(T::Quote, end - 1, end));
    p.skip_current();
    p.finish();
}

/// `{expr}` or `{expr:format}`: a nesting level, entered at its `{`.
fn hole(p: &mut Parser, open: usize, colon: Option<usize>, close: usize) {
    let entered = p.nest(|p| {
        p.start(N::Hole);
        p.builder.token(token(T::LBrace, open, open + 1));
        let closer = match colon {
            Some(c) => token(T::Colon, c, c + 1),
            None => token(T::RBrace, close, close + 1),
        };
        p.sub_parse(open + 1, closer, expr);
        if let Some(c) = colon {
            p.builder.token(closer);
            format(p, c + 1, close);
        }
        p.builder.token(token(T::RBrace, close, close + 1));
        p.finish();
    });
    if !entered {
        // Too deep: the bytes stay in the tree, unparsed.
        p.start(N::Error);
        p.builder.token(token(T::StringText, open, close + 1));
        p.finish();
    }
}

/// The format in `from..to`, between the hole's `:` and `}`.
fn format(p: &mut Parser, from: usize, to: usize) {
    if from == to {
        p.error_at(to, to + 1, "a format after `:`: `3`, `03`, `+` or `.1`");
        return;
    }
    p.builder.token(token(T::HoleFormat, from, to));
    let text = &p.src[from..to];
    if let Some(i) = text.bytes().position(|b| !format_byte(b)) {
        let width = text[i..].chars().next().map_or(1, char::len_utf8);
        let at = from + i;
        p.error_at(
            at,
            at + width,
            "a format of letters, digits, `_`, `+` and `.`",
        );
    }
}

fn token(kind: T, start: usize, end: usize) -> Token {
    Token {
        kind,
        start,
        len: end - start,
    }
}

/// The cursor a [`Parser::sub_parse`] sets aside.
struct Cursor {
    tokens: Vec<Token>,
    sig: Vec<usize>,
    pos: usize,
    raw: usize,
    term_used: bool,
    type_closer: Option<usize>,
    keyword_use: Option<super::recovery::KeywordUse>,
    arm_if: bool,
    claimed_colon: Option<usize>,
    window: Option<usize>,
    panicking: bool,
}

impl Parser<'_> {
    /// Runs `f` over the tokens of `from..closer`, then `closer`, which
    /// `f` sees as the end of the input (an error there names it) and
    /// which is left for the caller to add. What `f` does not take is
    /// skipped as an error, and panic mode is left as it was.
    fn sub_parse(&mut self, from: usize, closer: Token, f: fn(&mut Self)) {
        let (mut tokens, lex_errors) = lex(&self.src[from..closer.start]);
        for t in &mut tokens {
            t.start += from;
        }
        for e in lex_errors {
            self.sub_lex_error(LexError {
                start: e.start + from,
                end: e.end + from,
                ..e
            });
        }
        self.range_spellings_in(&tokens);
        tokens.push(closer);
        let sig: Vec<usize> = (0..tokens.len())
            .filter(|&i| !tokens[i].kind.is_trivia() && tokens[i].kind != T::Semi)
            .collect();
        let window = sig.len() - 1;
        let saved = Cursor {
            tokens: std::mem::replace(&mut self.tokens, tokens),
            sig: std::mem::replace(&mut self.sig, sig),
            pos: std::mem::replace(&mut self.pos, 0),
            raw: std::mem::replace(&mut self.raw, 0),
            term_used: std::mem::replace(&mut self.term_used, false),
            type_closer: self.type_closer.take(),
            keyword_use: self.keyword_use.take(),
            arm_if: std::mem::replace(&mut self.arm_if, false),
            claimed_colon: self.claimed_colon.take(),
            window: self.window.replace(window),
            panicking: self.panicking,
        };
        f(self);
        // A `;` before the close is a terminator, which no expression takes.
        if !self.at_eof() || self.at_term() {
            self.error("`:` or `}`");
            self.start(N::Error);
            while !self.at_eof() {
                self.term_used = false;
                self.bump();
            }
            self.finish();
        }
        // The window as it stands now: a token split in the hole (`>=` into
        // `>` `=`, split_current) moved the closer up a place.
        let closer_at = self.window.unwrap_or(window);
        self.flush_until(self.sig[closer_at]);
        self.tokens = saved.tokens;
        self.sig = saved.sig;
        self.pos = saved.pos;
        self.raw = saved.raw;
        self.term_used = saved.term_used;
        self.type_closer = saved.type_closer;
        self.keyword_use = saved.keyword_use;
        self.arm_if = saved.arm_if;
        self.claimed_colon = saved.claimed_colon;
        self.window = saved.window;
        self.panicking = saved.panicking;
    }

    fn sub_lex_error(&mut self, e: LexError) {
        self.lex_error(&e);
        self.late_error_starts.insert(e.start);
    }

    /// D-SYNTAX over `start..end`, where the parser wanted `expected`;
    /// it neither needs the current token nor enters panic mode.
    fn error_at(&mut self, start: usize, end: usize, expected: &str) {
        if self.panicking {
            return;
        }
        let found = found_text(&self.src[start..end], false);
        let span = self.span(start, end);
        self.errors
            .push(unexpected(span, &found, expected, "ldh help text"));
    }

    /// Moves past the current token, which the caller has added to the
    /// tree in pieces.
    fn skip_current(&mut self) {
        self.raw = self.sig[self.pos] + 1;
        self.pos += 1;
        self.term_used = false;
    }
}
