//! Names, errors and recovery: the reserved-word diagnostics, panic mode,
//! and the two list shapes that recover at each member.

use ldh_diag::{Code, Diagnostic};

use super::Parser;
use crate::error::{PlainError, PlainErrorKind, SyntaxError};
use crate::keyword::{is_reserved, scene_decl_reason};
use crate::syntax_kind::NodeKind;
use crate::token::{LexError, TokenKind};

/// Whether the `else` or `with` that starts a line could follow the `}`
/// that ends the line before: only then does joining them fix the program.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Joinable {
    Yes,
    No,
}

impl Parser<'_> {
    /// A declared or referenced name. A reserved word there is reported by
    /// name and taken as the name, so the parse goes on.
    pub fn name(&mut self) -> bool {
        if self.at(TokenKind::Ident) {
            if is_reserved(self.text()) {
                self.reserved_word();
            }
            self.bump();
            true
        } else {
            self.error("a name");
            false
        }
    }

    /// Reports the reserved word at the current token: D-CONST-SPELLING for
    /// `const`, D-ELSE-ON-NEW-LINE for `else` or `with` starting the line
    /// after a `}` (unfixed: a word read here could not follow that `}`),
    /// else D-RESERVED-NAME.
    pub fn reserved_word(&mut self) {
        let word = self.nth_text(0);
        let (start, end) = self.cur_range();
        let span = self.span(start, end);
        let d = if word == "const" {
            Diagnostic::new(
                Code::ConstSpelling,
                span.clone(),
                "const is not a declaration in LoadHigh",
            )
            .with_remedy("write let")
            .with_fix(span, "const", "let")
            .expect("D-CONST-SPELLING is fixable")
        } else if matches!(word, "else" | "with") && self.after_brace_line() {
            return self.else_on_new_line(Joinable::No);
        } else {
            let why = scene_decl_reason(word).map_or(String::new(), |w| format!(" ({w})"));
            Diagnostic::new(
                Code::ReservedName,
                span,
                format!("`{word}` is a reserved word{why}"),
            )
            .with_remedy("rename it")
        };
        self.coded(d);
    }

    /// The previous token is a `}` that ended its line, and the current one
    /// starts the next line.
    pub fn after_brace_line(&self) -> bool {
        self.pos > 0
            && self.gap_has_term(self.pos)
            && self.tokens[self.sig[self.pos - 1]].kind == TokenKind::RBrace
    }

    /// D-ELSE-ON-NEW-LINE at the current `else` or `with`, with the fix
    /// that joins it to the `}` where the word can follow it (and no comment
    /// sits between them, which the join would swallow). The caller goes on
    /// as if they were joined.
    pub fn else_on_new_line(&mut self, joinable: Joinable) {
        let word = self.nth_text(0);
        let (start, end) = self.cur_range();
        let brace_end = self.tokens[self.sig[self.pos - 1]].end();
        let gap = &self.src[brace_end..start];
        let mut d = Diagnostic::from_catalog(
            Code::ElseOnNewLine,
            self.span(start, end),
            &[("word", word)],
        )
        .expect("08's template");
        if joinable == Joinable::Yes && !gap.contains("//") && !gap.contains(';') {
            d = d
                .with_fix(self.span(brace_end, start), gap, " ")
                .expect("D-ELSE-ON-NEW-LINE is fixable");
        }
        self.coded(d);
        self.term_used = true;
    }

    /// Reports that `expected` was wanted here, unless already panicking,
    /// and enters panic mode.
    pub fn error(&mut self, expected: &'static str) {
        self.report(PlainErrorKind::Unexpected { expected });
    }

    /// Reports a plain error at the current token, unless already
    /// panicking, and enters panic mode. A token that did not lex was
    /// reported by the lexer, so there it only enters panic mode.
    pub fn report(&mut self, kind: PlainErrorKind) {
        if self.panicking {
            return;
        }
        self.panicking = true;
        let lexed_badly = !self.at_term()
            && self
                .lex_error_starts
                .binary_search(&self.cur_range().0)
                .is_ok();
        if lexed_badly {
            return;
        }
        let (start, end, found) = if self.at_term() {
            // At the terminator: the `;` or newline that made it.
            let from = self.sig[self.pos - 1] + 1;
            let t = self.tokens[from..]
                .iter()
                .find(|t| matches!(t.kind, TokenKind::Semi | TokenKind::Newline))
                .copied()
                .expect("a TERM's token");
            let found = if t.kind == TokenKind::Semi { ";" } else { "" };
            (t.start, t.end(), found.to_owned())
        } else {
            let (s, e) = self.cur_range();
            (s, e, self.src[s..e].to_owned())
        };
        let span = self.span(start, end);
        self.errors
            .push(SyntaxError::Plain(PlainError { span, kind, found }));
    }

    /// Reports like [`Parser::error`] but stays out of panic mode, for a
    /// stray token the caller skips itself.
    pub fn stray(&mut self, expected: &'static str) {
        if !self.panicking {
            self.error(expected);
            self.panicking = false;
        }
    }

    /// Reports the reserved word at the current token, takes it, and enters
    /// panic mode without a second error: where a statement or expression
    /// goes, the word is the whole mistake, and the rest of the line is
    /// skipped.
    pub fn misplaced_reserved_word(&mut self) {
        self.reserved_word();
        self.bump();
        self.panicking = true;
    }

    /// Records a coded diagnostic; it does not start panic mode, since the
    /// caller recovers in place.
    pub fn coded(&mut self, d: Diagnostic) {
        if !self.panicking {
            self.errors.push(SyntaxError::Coded(Box::new(d)));
        }
    }

    pub(super) fn lex_error(&mut self, e: &LexError) {
        let span = self.span(e.start, e.end);
        self.errors.push(SyntaxError::Plain(PlainError {
            span,
            kind: PlainErrorKind::Lex(e.kind),
            found: self.src[e.start..e.end].to_owned(),
        }));
    }

    /// After a list member: if the member went wrong, skips to the next TERM
    /// or to the list's own `close` outside any bracket the skip opened (a
    /// stray `)` is skipped too), wrapping what it skips in an Error node,
    /// and leaves panic mode. Skips at least one token when the member
    /// consumed none, so a list loop always ends.
    pub fn recover(&mut self, member_start: usize, close: Option<TokenKind>) {
        let stuck = self.pos == member_start && !self.at_term() && !self.at_eof();
        if !self.panicking && !stuck {
            return;
        }
        if !self.panicking {
            self.error("a statement or declaration");
        }
        self.start(NodeKind::Error);
        let mut depth = 0usize;
        while !self.at_eof() {
            if depth == 0 && self.pos > member_start && (self.at_term() || self.kind() == close) {
                break;
            }
            match self.nth(0) {
                Some(TokenKind::LBrace | TokenKind::LParen | TokenKind::LBrack) => depth += 1,
                Some(TokenKind::RBrace | TokenKind::RParen | TokenKind::RBrack) => {
                    depth = depth.saturating_sub(1);
                }
                _ => {}
            }
            self.term_used = false;
            self.bump();
        }
        self.finish();
        self.panicking = false;
    }

    /// A TERM-separated list of members up to `close` (not eaten), as
    /// ldh.lark's `(m (TERM m)*)? TERM? close`.
    /// `None` for the file's top level, which ends only at the end.
    pub fn term_list(&mut self, close: Option<TokenKind>, mut member: impl FnMut(&mut Self)) {
        let at_close = |p: &Self| close.is_some_and(|c| p.at(c));
        // Lark's lists take a TERM before the closer but not after the
        // opener: `{;}` is a list, `{; x}` is not.
        if close.is_some() && self.at_term() && self.nth(0).is_some_and(|k| Some(k) != close) {
            self.stray("the first member or a closing bracket");
        }
        loop {
            self.eat_term();
            if at_close(self) || self.at_eof() {
                return;
            }
            let start = self.pos;
            member(self);
            if !self.panicking
                && !self.at_term()
                && !at_close(self)
                && !self.at_eof()
                && self.pos != start
            {
                self.error("a new line, `;` or a closing bracket");
            }
            self.recover(start, close);
        }
    }

    /// `m ("," m)* ","?` then an optional TERM, up to `close` (not eaten).
    /// `min_one`: the list may not be empty; `trailing`: a trailing comma
    /// and a TERM before `close` are allowed.
    pub fn comma_list(
        &mut self,
        close: TokenKind,
        min_one: bool,
        trailing: bool,
        mut member: impl FnMut(&mut Self),
    ) {
        if !min_one && self.at(close) {
            return;
        }
        loop {
            member(self);
            if self.panicking || !self.eat(TokenKind::Comma) {
                break;
            }
            if trailing && (self.at(close) || (self.at_term() && self.nth(0) == Some(close))) {
                break;
            }
        }
        if trailing && self.nth(0) == Some(close) {
            self.eat_term();
        }
    }
}
