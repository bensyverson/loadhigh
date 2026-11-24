//! Names, errors and recovery: the reserved-word and contextual-keyword
//! diagnostics, panic mode, and the two list shapes that recover at each
//! member.

use ldh_diag::{Code, Diagnostic};

use super::Parser;
use super::items::{declares_a_callable, misplaced_callable};
use crate::error::{found_text, lex_error, too_deep, unexpected};
use crate::keyword::{
    ANIM_ASSIGNED, KeywordContext, is_reserved, keyword_construct, scene_decl_reason, system_event,
};
use crate::syntax_kind::NodeKind;
use crate::token::{LexError, TokenKind};

/// What went wrong at the current token, when no code of its own names it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Problem {
    /// The parser wanted `expected`: D-SYNTAX.
    Unexpected { expected: &'static str },
    /// The input nests past `limit` levels: D-NESTING-TOO-DEEP.
    TooDeep { limit: usize },
}

/// A contextual keyword read where a name could also have stood: the
/// keyword reading won (rulings ▸ Twenty-third round 2), so an error at the
/// very next token means the word was written as a name.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct KeywordUse {
    /// The keyword's index among the significant tokens.
    index: usize,
    context: KeywordContext,
}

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

    /// The event an `event` item declares or an `emit` names: a system
    /// event's name, `press`, `release` or `hit`, is D-RESERVED-NAME there
    /// and taken as the name (rulings ▸ Eighty-first round 5).
    pub fn event_name(&mut self) -> bool {
        if self.at(TokenKind::Ident)
            && let Some(what) = system_event(self.text())
        {
            let word = self.text();
            let (start, end) = self.cur_range();
            let d = Diagnostic::new(
                Code::ReservedName,
                self.span(start, end),
                format!("`{word}` is the system's {what}; no program event can take its name"),
            )
            .with_remedy(
                "name the event something else; press, release and hit are the system's events",
            );
            self.coded(d);
        }
        self.name()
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

    /// The current word starts a wait form written without its `await`
    /// (diagnostics audit ▸ Names, leaf `8nOxFM`): `say` or `menu`, both
    /// reserved, so never a name here; `fade` before `in` or `out`; or
    /// `dialog` before a word or a string on its line. `fade` and `dialog`
    /// are contextual, so as a name (`fade = 3`, `dialog(x)`) they are not.
    /// Only at a statement's start or as a whole right-hand side, the
    /// places `await` may stand.
    pub fn at_wait_without_await(&self) -> bool {
        // Alone on its line the word is no statement begun.
        if !self.at(TokenKind::Ident) || self.nth_term(1) {
            return false;
        }
        match self.text() {
            "say" | "menu" => true,
            "fade" => matches!(self.nth_text(1), "in" | "out"),
            "dialog" => {
                matches!(self.nth(1), Some(TokenKind::Ident | TokenKind::String))
                    && !is_reserved(self.nth_text(1))
            }
            _ => false,
        }
    }

    /// Whether the parser is inside a test's block.
    pub fn set_in_test(&mut self, in_test: bool) {
        self.in_test = in_test;
    }

    /// D-WAIT-WITHOUT-AWAIT at the current word, with the fix that inserts
    /// `await ` before it; the caller parses the wait form as if it were
    /// there. In a test, which cannot wait (D-TEST-WAITS), no `await` is
    /// inserted and the remedy names the move.
    pub fn wait_without_await(&mut self) {
        let form = self.nth_text(0);
        let (start, end) = self.cur_range();
        let d = Diagnostic::from_catalog(
            Code::WaitWithoutAwait,
            self.span(start, end),
            &[("form", form)],
        )
        .expect("08's template, filled with its holes");
        let d = if self.in_test {
            d.with_remedy(format!(
                "move the {form} into the game's scripts; a test's statements run between ticks and cannot wait"
            ))
        } else {
            d.with_fix(self.span(start, start), "", "await ")
                .expect("D-WAIT-WITHOUT-AWAIT is fixable")
        };
        self.coded(d);
    }

    /// D-STATEMENT-IN-ARM at the current word, which starts a statement
    /// where a match arm's body (an expression or a block) stands; enters
    /// panic mode, so the arm's recovery skips the statement unreported.
    pub fn statement_in_arm(&mut self) {
        let word = self.nth_text(0);
        let (start, end) = self.cur_range();
        let d = Diagnostic::from_catalog(
            Code::StatementInArm,
            self.span(start, end),
            &[("word", word)],
        )
        .expect("08's template, filled with its holes");
        // In braces the arm runs the same statement (rulings ▸
        // Hundred-twenty-first round 8).
        let d = match self.arm_statement_end() {
            Some(to) => d
                .clone()
                .with_fix(self.span(start, start), "", "{ ")
                .and_then(|d| d.with_fix(self.span(to, to), "", " }"))
                .unwrap_or(d),
            None => d,
        };
        self.coded(d);
        self.panicking = true;
    }

    /// Where the statement starting at the current token, a match arm's
    /// body, ends: before the first `,` or closing bracket outside the
    /// brackets it opens, or a TERM there. None where the input ends first.
    fn arm_statement_end(&self) -> Option<usize> {
        let mut depth = 0usize;
        let mut i = self.pos;
        while i < self.end() {
            let t = self.tokens[self.sig[i]];
            if depth == 0 && i > self.pos && self.gap_has_term(i) {
                break;
            }
            match t.kind {
                TokenKind::LBrace | TokenKind::LParen | TokenKind::LBrack => depth += 1,
                TokenKind::RBrace | TokenKind::RParen | TokenKind::RBrack if depth == 0 => break,
                TokenKind::RBrace | TokenKind::RParen | TokenKind::RBrack => depth -= 1,
                TokenKind::Comma if depth == 0 => break,
                _ => {}
            }
            i += 1;
        }
        if i >= self.end() || i == self.pos {
            return None;
        }
        Some(self.tokens[self.sig[i - 1]].end())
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
        } else {
            // No fix: the remedy promises none.
            d = d.with_remedy(format!("write }} {word} {{ on one line"));
        }
        self.coded(d);
        self.term_used = true;
    }

    /// Takes the contextual keyword at the current token, which begins
    /// something in `context` where a name could also have stood.
    pub fn bump_keyword(&mut self, context: KeywordContext) {
        self.keyword_use = Some(KeywordUse {
            index: self.pos,
            context,
        });
        self.bump();
    }

    /// Reports that `expected` was wanted here, unless already panicking,
    /// and enters panic mode.
    pub fn error(&mut self, expected: &'static str) {
        self.report(Problem::Unexpected { expected });
    }

    /// Reports `problem` at the current token, unless already panicking,
    /// and enters panic mode. A token that did not lex was reported by the
    /// lexer, so there it only enters panic mode. Right after a contextual
    /// keyword, a token that is not a word or a number means the keyword
    /// was written as a name: D-KEYWORD-AS-NAME at the keyword instead.
    pub fn report(&mut self, problem: Problem) {
        if self.panicking {
            return;
        }
        self.panicking = true;
        let lexed_badly = !self.at_term() && self.reported_at(self.cur_range().0);
        if lexed_badly {
            self.withhold_range_fix();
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
        if let Problem::Unexpected { .. } = problem
            && let Some(d) = self.keyword_as_name(&found)
        {
            self.errors.push(d);
            return;
        }
        // Each level an unclosed nest leaves open would report the end of
        // the input again: once is enough.
        let at_end = self.at_eof() && !self.at_term();
        if at_end && self.errors.last().is_some_and(|e| e.primary.start == start) {
            return;
        }
        if let Problem::Unexpected { expected } = problem
            && !self.at_term()
            && let Some(d) = self.slip(expected)
        {
            self.errors.push(d);
            return;
        }
        let span = self.span(start, end);
        let shown = found_text(&found, at_end);
        self.errors.push(match problem {
            Problem::Unexpected { expected } => {
                unexpected(span, &shown, expected, self.help_page())
            }
            Problem::TooDeep { limit } => too_deep(span, &shown, limit),
        });
    }

    /// D-KEYWORD-AS-NAME, if the current token, whose text is `found`
    /// (empty at a TERM or the end), directly follows a contextual keyword
    /// read where a name could also have stood, and is not a word or a
    /// number (which would mean the keyword's statement went wrong).
    fn keyword_as_name(&self, found: &str) -> Option<Diagnostic> {
        let k = self.keyword_use?;
        // TERMs are not significant tokens, so the next one may stand between
        // the keyword and here: if it was taken, the keyword's statement ended
        // (`power_cycle` then `)` on the next line).
        if self.pos != k.index + 1 || (!self.at_term() && self.gap_has_term(self.pos)) {
            return None;
        }
        let first = found.chars().next();
        if first.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_') {
            return None;
        }
        let token = self.tokens[self.sig[k.index]];
        let word = token.text(self.src);
        let construct = keyword_construct(k.context, word)?;
        let thing = match first {
            Some('(') if k.context == KeywordContext::Await => "task",
            Some('(') => "proc",
            Some(':') => "field",
            _ => "variable",
        };
        let d = Diagnostic::from_catalog(
            Code::KeywordAsName,
            self.span(token.start, token.end()),
            &[("word", word), ("construct", construct), ("thing", thing)],
        )
        .expect("08's template");
        Some(if word == "anim" && found == "=" {
            d.with_remedy(ANIM_ASSIGNED)
        } else {
            d
        })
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
            self.errors.push(d);
        }
    }

    pub(super) fn lex_error(&mut self, e: &LexError) {
        let span = self.span(e.start, e.end);
        self.errors
            .push(lex_error(span, &self.src[e.start..e.end], e.kind));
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
    /// `(m (TERM m)*)? TERM? close`.
    /// `None` for the file's top level, which ends only at the end.
    pub fn term_list(&mut self, close: Option<TokenKind>, mut member: impl FnMut(&mut Self)) {
        let at_close = |p: &Self| close.is_some_and(|c| p.at(c));
        // A list takes a TERM before the closer but not after the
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
            // Inside any braces, a callable declared where a member starts is
            // misplaced, whatever the list holds (08 ▸ D-CALLABLE-NOT-TOP-LEVEL).
            if close.is_some() && declares_a_callable(self) {
                misplaced_callable(self);
            } else {
                member(self);
            }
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
        // The list takes a TERM before `close`, so a TERM here is taken
        // whatever follows, and a wrong token after it is the error. Not after a member that went wrong: recovery skips to the
        // TERM.
        if trailing && !self.panicking {
            self.eat_term();
        }
    }
}
