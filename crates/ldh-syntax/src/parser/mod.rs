//! The recursive-descent parser over the token stream.
//!
//! **The newline rule.** The parser sees the significant tokens (not trivia,
//! not `;`) and, between two of them, a *gap*. A gap holds a terminator
//! (TERM, in the grammar's terms) if it holds a `;`, or a newline after a token
//! that does not continue the line (02 ▸ Lexical rules). That looks only at
//! the token before the newline, as the rule says, and collapses runs for
//! free: a gap holds one TERM or none. The gap before the first token never
//! holds one. The parser reads the TERM as a token of its own: until it is
//! eaten, no real token is "current". Two exceptions need the parser: the
//! `>` that closes a `ring<…>` type is not an operator (S4 edit E2), so the
//! type parser marks it and the gap after it is read accordingly; and the
//! rule's one look ahead, a break before `part` after a sprite's frame list
//! or a part, which the sprite parser drops (`assets::eat_break_before_part`).
//!
//! **Recovery.** The first error in a statement or member is reported and
//! puts the parser in panic mode, in which further errors are dropped; the
//! enclosing list then skips to the next TERM or closing bracket (02 ▸
//! Notes: recovery resynchronizes at TERM and `}`), so one bad line gives
//! one error and the rest of the file is still parsed.

mod assets;
mod bitmix;
mod coalesce;
mod condition;
mod conditional;
mod depth;
mod exprs;
mod forms;
mod items;
mod match_stmt;
mod owner;
mod recovery;
mod slips;
mod spelling;
mod stmts;
mod template;
mod var_slip;

use crate::cst::{Builder, Checkpoint, MAX_DEPTH, SyntaxNode};
use ldh_diag::Diagnostic;

use crate::error::LineIndex;
use crate::keyword::{continues_after_word, is_reserved};
use crate::syntax_kind::NodeKind;
use crate::token::{LexError, Token, TokenKind};

/// Parses a token stream into a tree and the syntax errors.
pub(crate) fn parse_tokens(
    file: &str,
    source: &str,
    tokens: Vec<Token>,
    lex_errors: &[LexError],
) -> (SyntaxNode, Vec<Diagnostic>) {
    let sig = (0..tokens.len())
        .filter(|&i| !tokens[i].kind.is_trivia() && tokens[i].kind != TokenKind::Semi)
        .collect();
    let mut p = Parser {
        file,
        src: source,
        tokens,
        sig,
        pos: 0,
        raw: 0,
        term_used: false,
        type_closer: None,
        panicking: false,
        in_test: false,
        arm_if: false,
        cond_end: None,
        step_closer: None,
        claimed_colon: None,
        window: None,
        depth: 0,
        lex_error_starts: lex_errors.iter().map(|e| e.start).collect(),
        late_error_starts: std::collections::HashSet::new(),
        deep_item: false,
        keyword_use: None,
        builder: Builder::default(),
        errors: Vec::new(),
        lines: LineIndex::new(source),
    };
    for e in lex_errors {
        p.lex_error(e);
    }
    p.range_spellings();
    p.builder.start(NodeKind::SourceFile);
    items::source_file(&mut p);
    p.flush_until(p.tokens.len());
    let root = p.builder.into_root();
    let mut errors = p.errors;
    errors.sort_by_key(|e| e.primary.start);
    (root, errors)
}

pub(crate) struct Parser<'a> {
    file: &'a str,
    src: &'a str,
    tokens: Vec<Token>,
    /// Indices into `tokens` of the significant tokens.
    sig: Vec<usize>,
    /// The current significant token, an index into `sig`.
    pos: usize,
    /// The first token not yet in the tree, an index into `tokens`.
    raw: usize,
    /// The TERM in the gap before `pos` has been eaten.
    term_used: bool,
    /// The `sig` index of a `>` that closed a `ring<…>` type.
    type_closer: Option<usize>,
    panicking: bool,
    /// The parser is inside a test's block, where no `await` can be
    /// written (D-TEST-WAITS), so D-WAIT-WITHOUT-AWAIT offers no fix.
    in_test: bool,
    /// The expression about to be parsed is a match arm's body that starts
    /// with `if`; taken by that if expression (conditional.rs ▸ if_expr).
    arm_if: bool,
    /// The `sig` index just after the condition of an `if` or `else if`,
    /// where its block's `{` is wanted (slips.rs: `if x = 1`).
    cond_end: Option<usize>,
    /// The `sig` index of the second sign of a slipped `x++` or `x--`,
    /// which ends its statement as a `>` closing a type does (slips.rs).
    step_closer: Option<usize>,
    /// The `sig` index of a `:` that the enclosing construct takes as its
    /// own (`expect within E : C`, an array rule's `A..B : E`), which no
    /// C conditional inside it may read as its own (conditional.rs ▸
    /// claiming_colon).
    claimed_colon: Option<usize>,
    /// While a hole's expression is parsed, the `sig` index of the token
    /// that ends it, which the parser sees as the end of the input
    /// (template.rs).
    window: Option<usize>,
    /// How many [`Parser::nest`] levels enclose the current token.
    depth: usize,
    /// Where each of the file's lex errors starts, in order: tokens already
    /// reported.
    lex_error_starts: Vec<usize>,
    /// Where each token already reported after lexing starts: a hole's lex
    /// errors and every `...`. A set, so that many of them, each found
    /// while the file's own errors are already in order, cost no shifting.
    late_error_starts: std::collections::HashSet<usize>,
    /// The current item already reached the tree's depth limit.
    deep_item: bool,
    builder: Builder,
    errors: Vec<Diagnostic>,
    /// The contextual keyword last read where a name could also have stood.
    keyword_use: Option<recovery::KeywordUse>,
    lines: LineIndex,
}

impl<'a> Parser<'a> {
    // ---- the cursor ---------------------------------------------------------

    fn gap_has_term(&self, i: usize) -> bool {
        if i == 0 || i > self.sig.len() {
            return false;
        }
        let prev = self.sig[i - 1];
        let end = self.sig.get(i).copied().unwrap_or(self.tokens.len());
        let mut newline = false;
        for t in &self.tokens[prev + 1..end] {
            match t.kind {
                TokenKind::Semi => return true,
                TokenKind::Newline => newline = true,
                _ => {}
            }
        }
        newline && !self.continues(i - 1)
    }

    fn continues(&self, i: usize) -> bool {
        let t = self.tokens[self.sig[i]];
        match t.kind {
            TokenKind::Gt if self.type_closer == Some(i) => false,
            TokenKind::Plus | TokenKind::Minus if self.step_closer == Some(i) => false,
            TokenKind::Ident => continues_after_word(t.text(self.src)),
            k => k.continues_line(),
        }
    }

    pub fn at_term(&self) -> bool {
        !self.term_used && self.gap_has_term(self.pos)
    }

    pub fn eat_term(&mut self) -> bool {
        let at = self.at_term();
        if at {
            self.term_used = true;
        }
        at
    }

    /// Where the parser stands, for [`Parser::recover`].
    pub fn mark(&self) -> usize {
        self.pos
    }

    pub fn at_eof(&self) -> bool {
        self.pos >= self.end()
    }

    /// The `sig` index the input ends at: its end, or a hole's.
    fn end(&self) -> usize {
        self.window.unwrap_or(self.sig.len())
    }

    /// The current token's kind; None at a TERM or the end.
    pub fn kind(&self) -> Option<TokenKind> {
        if self.at_term() {
            return None;
        }
        self.nth(0)
    }

    /// The kind `n` significant tokens ahead, ignoring TERMs.
    pub fn nth(&self, n: usize) -> Option<TokenKind> {
        self.sig[..self.end()]
            .get(self.pos + n)
            .map(|&i| self.tokens[i].kind)
    }

    pub fn nth_text(&self, n: usize) -> &'a str {
        self.sig[..self.end()]
            .get(self.pos + n)
            .map_or("", |&i| self.tokens[i].text(self.src))
    }

    /// The gap before the token `n` ahead holds a TERM (n ≥ 1).
    pub fn nth_term(&self, n: usize) -> bool {
        self.gap_has_term(self.pos + n)
    }

    pub fn text(&self) -> &'a str {
        if self.at_term() { "" } else { self.nth_text(0) }
    }

    pub fn at(&self, kind: TokenKind) -> bool {
        self.kind() == Some(kind)
    }

    pub fn at_word(&self, word: &str) -> bool {
        self.at(TokenKind::Ident) && self.text() == word
    }

    pub fn at_any_word(&self, words: &[&str]) -> bool {
        self.at(TokenKind::Ident) && words.contains(&self.text())
    }

    // ---- building -----------------------------------------------------------

    fn flush_until(&mut self, end: usize) {
        while self.raw < end {
            self.builder.token(self.tokens[self.raw]);
            self.raw += 1;
        }
    }

    fn flush_trivia(&mut self) {
        let end = self.sig.get(self.pos).copied().unwrap_or(self.tokens.len());
        self.flush_until(end);
    }

    /// Adds the current token to the tree and moves past it (and past an
    /// eaten TERM).
    pub fn bump(&mut self) {
        if self.at_eof() {
            return;
        }
        self.flush_trivia();
        self.flush_until(self.sig[self.pos] + 1);
        self.pos += 1;
        self.term_used = false;
    }

    pub fn eat(&mut self, kind: TokenKind) -> bool {
        let at = self.at(kind);
        if at {
            self.bump();
        }
        at
    }

    /// Eats a `.` only where it touches the operand before it: a path's or
    /// a place's dot. A spaced one is left for the caller's error: it is
    /// an LDOT (02 ▸ Lexical rules), which no path takes.
    pub fn eat_touching_dot(&mut self) -> bool {
        self.dot_touches_operand() && self.eat(TokenKind::Dot)
    }

    pub fn eat_word(&mut self, word: &str) -> bool {
        let at = self.at_word(word);
        if at {
            self.bump();
        }
        at
    }

    pub fn expect(&mut self, kind: TokenKind, what: &'static str) -> bool {
        let at = self.eat(kind);
        if !at {
            self.error(what);
        }
        at
    }

    pub fn expect_word(&mut self, word: &'static str) -> bool {
        let at = self.eat_word(word);
        if !at {
            self.error(word);
        }
        at
    }

    /// One of `words`, else an error naming `what`.
    pub fn expect_any_word(&mut self, words: &[&str], what: &'static str) -> bool {
        if self.at_any_word(words) {
            self.bump();
            true
        } else {
            self.error(what);
            false
        }
    }

    pub fn start(&mut self, kind: NodeKind) {
        self.flush_trivia();
        self.builder.start(kind);
    }

    pub fn finish(&mut self) {
        if !self.builder.finish() {
            self.too_deep(MAX_DEPTH);
        }
    }

    pub fn checkpoint(&mut self) -> Checkpoint {
        self.flush_trivia();
        self.builder.checkpoint()
    }

    pub fn start_at(&mut self, cp: Checkpoint, kind: NodeKind) {
        self.builder.start_at(cp, kind);
    }

    /// Splits the current token into its first `len` bytes, as `first`, and
    /// the rest, as `rest`: where only the shorter token can come, the
    /// grammar reads it so (`>=` after a ring's size is `>` `=`).
    pub fn split_current(&mut self, len: usize, first: TokenKind, rest: TokenKind) {
        let i = self.sig[self.pos];
        let t = self.tokens[i];
        debug_assert!(0 < len && len < t.len);
        self.tokens[i] = Token {
            kind: first,
            start: t.start,
            len,
        };
        self.tokens.insert(
            i + 1,
            Token {
                kind: rest,
                start: t.start + len,
                len: t.len - len,
            },
        );
        for s in &mut self.sig[self.pos + 1..] {
            *s += 1;
        }
        self.sig.insert(self.pos + 1, i + 1);
        if let Some(w) = &mut self.window {
            *w += 1;
        }
    }

    /// Marks the token just bumped as the `>` that closes a `ring<…>`.
    pub fn mark_type_closer(&mut self) {
        self.type_closer = Some(self.pos - 1);
    }

    // ---- positions ----------------------------------------------------------

    pub fn cur_range(&self) -> (usize, usize) {
        match self.sig.get(self.pos) {
            Some(&i) => (self.tokens[i].start, self.tokens[i].end()),
            None => (self.src.len(), self.src.len()),
        }
    }

    pub fn span(&self, start: usize, end: usize) -> ldh_diag::Span {
        self.lines.span(self.file, self.src, start, end)
    }

    /// The current token is a `.` that directly follows, with no space, a
    /// token that can end an operand: a word that is not reserved, a literal
    /// or a closing bracket. Such a `.` is a field access; any other starts
    /// an implicit member, `.down`, so `return.up` returns `.up` (rulings ▸
    /// Twenty-fifth round 1, Twenty-eighth round 5).
    pub fn dot_touches_operand(&self) -> bool {
        if self.kind() != Some(TokenKind::Dot) || self.pos == 0 {
            return false;
        }
        let prev = self.tokens[self.sig[self.pos - 1]];
        prev.end() == self.cur_range().0
            && match prev.kind {
                TokenKind::Ident => !is_reserved(prev.text(self.src)),
                k => matches!(
                    k,
                    TokenKind::Int
                        | TokenKind::Hex
                        | TokenKind::Bin
                        | TokenKind::Fixed
                        | TokenKind::String
                        | TokenKind::RawString
                        | TokenKind::Char
                        | TokenKind::RParen
                        | TokenKind::RBrack
                ),
            }
    }

    /// The span of the token `n` back (1 = the token just bumped).
    pub fn prev_range(&self, n: usize) -> (usize, usize) {
        let t = self.tokens[self.sig[self.pos - n]];
        (t.start, t.end())
    }

    pub fn source(&self) -> &'a str {
        self.src
    }

    /// A comment lies in the bytes `start..end`.
    pub fn comment_within(&self, start: usize, end: usize) -> bool {
        let first = self.tokens.partition_point(|t| t.start < start);
        self.tokens[first..]
            .iter()
            .take_while(|t| t.start < end)
            .any(|t| t.kind == TokenKind::Comment)
    }
}
