//! `var` starting a condition's clause, Swift's `if var b` and
//! `if var t = b`: D-VAR-IN-CONDITION (rulings ▸ Fifty-first round 3,
//! question 364). There is no `if var`; the clause is read as `let`, so the
//! rest of the statement still parses. The fix writes `let` only where the
//! clause's scope never writes through or lends a name it binds, since
//! there a `let` would be D-LET-REASSIGNED: the parser cannot tell a
//! reference, whose fields a `let` may write, from a record value, whose
//! fields it may not, so any write to a place the name starts counts.
//! `var` with no name after it is a name, D-RESERVED-NAME as before.

use ldh_diag::{Code, Diagnostic};

use super::Parser;
use crate::keyword::is_reserved;
use crate::syntax_kind::NodeKind;
use crate::token::TokenKind as T;

/// The statement whose condition holds the clause.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum CondOf {
    /// An `if` or an `else if`: the clause's scope is the block after it.
    If,
    /// A `guard`: the scope is the rest of the enclosing block.
    Guard,
    /// A `while`, whose condition binds nothing: no fix.
    While,
}

/// The clause after the `var`, as `sig` indices.
struct Clause {
    /// The first token after `var`.
    first: usize,
    /// The first token past the clause.
    stop: usize,
    /// Where the pattern ends: the clause's `=`, or `stop`.
    pattern_end: usize,
}

impl Parser<'_> {
    /// At `var` then a name or `(` on the same line, where a condition's
    /// clause starts: the slip, not a misused reserved word.
    pub(super) fn at_var_slip(&self) -> bool {
        self.at_word("var")
            && !self.nth_term(1)
            && match self.nth(1) {
                Some(T::Ident) => !is_reserved(self.nth_text(1)),
                Some(T::LParen) => true,
                _ => false,
            }
    }

    /// Reports D-VAR-IN-CONDITION at the current `var`, which the caller
    /// then reads as its clause's `let` (or, in a `while`, skips).
    pub(super) fn var_slip(&mut self, of: CondOf) {
        let clause = self.slip_clause(of);
        let text = self.clause_text(&clause);
        let binders = self.binders(&clause);
        let (start, end) = self.cur_range();
        let span = self.span(start, end);
        let name = binders.first().copied().unwrap_or("it");
        let copy = if name == "t" { "u" } else { "t" };
        let (kw, place) = match of {
            CondOf::Guard => ("guard", "after the guard"),
            _ => ("if", "inside the block"),
        };
        let args = [
            ("kw", kw),
            ("clause", text.as_str()),
            ("place", place),
            ("copy", copy),
            ("name", name),
        ];
        let d = if of == CondOf::While {
            // The shared remedy names an `if let` in the while's place, and
            // there is no `while let`: the while's remedy is its own.
            Diagnostic::from_catalog_also(Code::VarInCondition, span, &args)
                .expect("08's while wording")
                .with_remedy(format!("unwrap it inside the loop: if let {text} {{ … }}"))
        } else {
            let d = Diagnostic::from_catalog(Code::VarInCondition, span.clone(), &args)
                .expect("08's template");
            if self.scope_writes(&clause, of, &binders) {
                d
            } else {
                d.with_fix(span, "var", "let")
                    .expect("D-VAR-IN-CONDITION is fixable")
            }
        };
        self.coded(d);
    }

    /// Skips the current `var` and its clause into an Error node, after
    /// [`Parser::var_slip`] reported it: a `while`'s condition, which
    /// binds nothing, so the loop's `max` and block still parse (review
    /// rv125 F4; panic mode would skip the block too).
    pub(super) fn skip_slip_clause(&mut self, of: CondOf) {
        let stop = self.slip_clause(of).stop;
        self.start(NodeKind::Error);
        while self.pos < stop && !self.at_eof() {
            self.bump();
        }
        self.finish();
    }

    fn sig_kind(&self, i: usize) -> Option<T> {
        self.sig.get(i).map(|&t| self.tokens[t].kind)
    }

    fn sig_text(&self, i: usize) -> &str {
        self.sig
            .get(i)
            .map_or("", |&t| self.tokens[t].text(self.src))
    }

    /// The clause after the current `var`: to a `,`, a `{`, `else` (a
    /// guard's), `max` (a while's) or a line's end, outside brackets.
    fn slip_clause(&self, of: CondOf) -> Clause {
        let first = self.pos + 1;
        let mut depth = 0usize;
        let mut pattern_end = None;
        let mut i = first;
        while i < self.sig.len() {
            let k = self.sig_kind(i);
            if depth == 0 {
                let word = self.sig_text(i);
                let ends = (i > first && self.gap_has_term(i))
                    || matches!(k, Some(T::Comma | T::LBrace | T::RParen | T::RBrack))
                    || (k == Some(T::Ident)
                        && (word == "else" || (of == CondOf::While && word == "max")));
                if ends {
                    break;
                }
                if k == Some(T::Eq) && pattern_end.is_none() {
                    pattern_end = Some(i);
                }
            }
            match k {
                Some(T::LParen | T::LBrack) => depth += 1,
                Some(T::RParen | T::RBrack) => depth -= 1,
                _ => {}
            }
            i += 1;
        }
        Clause {
            first,
            stop: i,
            pattern_end: pattern_end.unwrap_or(i),
        }
    }

    /// The clause as written, or its pattern then `= …` when it spans lines.
    fn clause_text(&self, c: &Clause) -> String {
        let range = |from: usize, to: usize| {
            if to <= from {
                return "";
            }
            let a = self.tokens[self.sig[from]].start;
            let b = self.tokens[self.sig[to - 1]].end();
            &self.src[a..b]
        };
        let whole = range(c.first, c.stop);
        if !whole.contains('\n') {
            return whole.to_owned();
        }
        format!("{} = …", range(c.first, c.pattern_end))
    }

    /// The names the clause's pattern binds: its words that are no member
    /// (after `.`), no variant called (before `(`) and no `_`.
    fn binders(&self, c: &Clause) -> Vec<&str> {
        (c.first..c.pattern_end)
            .filter(|&i| self.sig_kind(i) == Some(T::Ident))
            .filter(|&i| !matches!(self.sig_kind(i - 1), Some(T::Dot | T::QuestionDot)))
            .filter(|&i| self.sig_kind(i + 1) != Some(T::LParen))
            .map(|i| self.sig_text(i))
            .filter(|w| *w != "_" && !is_reserved(w))
            .collect()
    }

    /// Whether the clause's scope assigns, or writes a place starting with,
    /// or lends (`&`) one of `names`. Over-reads on purpose (a shadowing
    /// `let` of the name, a bitwise `a & b`): a fix withheld is never wrong.
    fn scope_writes(&self, c: &Clause, of: CondOf, names: &[&str]) -> bool {
        let Some((from, to)) = self.slip_scope(c.stop, of) else {
            return true;
        };
        (from..to).any(|i| {
            self.sig_kind(i) == Some(T::Ident)
                && names.contains(&self.sig_text(i))
                && match self.sig_kind(i - 1) {
                    Some(T::Dot | T::QuestionDot) => false,
                    Some(T::Amp) => true,
                    _ => self
                        .sig_kind(self.place_end(i + 1))
                        .is_some_and(T::is_assign_op),
                }
        })
    }

    /// Past the `.name`, `?.name` and `[…]` steps that start at `i`.
    fn place_end(&self, mut i: usize) -> usize {
        loop {
            match self.sig_kind(i) {
                Some(T::Dot | T::QuestionDot) if self.sig_kind(i + 1) == Some(T::Ident) => i += 2,
                Some(T::LBrack) => i = self.past_close(i),
                _ => return i,
            }
        }
    }

    /// Past the bracket that closes the one opening at `i`.
    fn past_close(&self, i: usize) -> usize {
        let mut depth = 0usize;
        for j in i..self.sig.len() {
            match self.sig_kind(j) {
                Some(T::LParen | T::LBrack | T::LBrace) => depth += 1,
                Some(T::RParen | T::RBrack | T::RBrace) => {
                    depth -= 1;
                    if depth == 0 {
                        return j + 1;
                    }
                }
                _ => {}
            }
        }
        self.sig.len()
    }

    /// The tokens the clause's names are in scope over: an `if`'s block,
    /// or, after a guard, the rest of the enclosing block.
    fn slip_scope(&self, stop: usize, of: CondOf) -> Option<(usize, usize)> {
        if of == CondOf::Guard {
            let mut depth = 0usize;
            for j in stop..self.sig.len() {
                match self.sig_kind(j) {
                    Some(T::LParen | T::LBrack | T::LBrace) => depth += 1,
                    Some(T::RParen | T::RBrack | T::RBrace) => {
                        if depth == 0 {
                            return Some((stop, j));
                        }
                        depth -= 1;
                    }
                    _ => {}
                }
            }
            return Some((stop, self.sig.len()));
        }
        let mut depth = 0usize;
        for j in stop..self.sig.len() {
            match self.sig_kind(j) {
                Some(T::LBrace) if depth == 0 => return Some((j + 1, self.past_close(j) - 1)),
                Some(T::LParen | T::LBrack) => depth += 1,
                Some(T::RParen | T::RBrack) => depth = depth.checked_sub(1)?,
                _ => {}
            }
        }
        None
    }
}
