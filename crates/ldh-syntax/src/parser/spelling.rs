//! Spellings from other languages that the parser recognizes, reports with a
//! fix, and reads as LoadHigh's own so the rest of the file still parses:
//! `...` (D-RANGE-SPELLING), `struct` (D-RECORD-SPELLING) and `x is Fire`
//! (D-BARE-MEMBER), rulings ▸ Twenty-eighth round 1, 5 and 10, and the test
//! statement's old `sram` (D-SAV-SPELLING, Twenty-ninth round 6). The others,
//! `const`, `and`/`or`/`not` and the conditionals, live beside the forms
//! they recover (recovery.rs, exprs.rs, conditional.rs).

use ldh_diag::{Code, Diagnostic};

use super::Parser;
use crate::keyword::is_reserved;
use crate::token::{Token, TokenKind};

impl Parser<'_> {
    /// D-RANGE-SPELLING at every `...`, which the range rule reads as `..=`.
    /// Where no range stands, the parse fails at the token without a second
    /// error: it is marked as already reported, like text that did not lex.
    pub(super) fn range_spellings(&mut self) {
        let tokens = std::mem::take(&mut self.tokens);
        self.range_spellings_in(&tokens);
        self.tokens = tokens;
    }

    /// [`Parser::range_spellings`] over `tokens`, a hole's (template.rs).
    pub(super) fn range_spellings_in(&mut self, tokens: &[Token]) {
        let dots: Vec<(usize, usize)> = tokens
            .iter()
            .filter(|t| t.kind == TokenKind::DotDotDot)
            .map(|t| (t.start, t.end()))
            .collect();
        for (start, end) in dots {
            let span = self.span(start, end);
            let d = Diagnostic::from_catalog(Code::RangeSpelling, span.clone(), &[])
                .expect("08's template")
                .with_fix(span, "...", "..=")
                .expect("D-RANGE-SPELLING is fixable");
            self.errors.push(d);
            self.late_error_starts.insert(start);
        }
    }

    /// Whether the token starting at `start` was already reported, by the
    /// lexer or as a `...`.
    pub(super) fn reported_at(&self, start: usize) -> bool {
        self.lex_error_starts.binary_search(&start).is_ok()
            || self.late_error_starts.contains(&start)
    }

    /// The parse failed at the current token. If it is a `...`, no range
    /// stands there (`g(...)`), so `..=` would not parse either: its
    /// D-RANGE-SPELLING keeps the message and loses the fix.
    pub(super) fn withhold_range_fix(&mut self) {
        if self.kind() != Some(TokenKind::DotDotDot) {
            return;
        }
        let start = self.cur_range().0;
        if let Some(d) = self
            .errors
            .iter_mut()
            .find(|d| d.code == Code::RangeSpelling && d.primary.start == start)
        {
            d.fixes.clear();
        }
    }

    /// At an item's start: `struct` then a name on the same line, which is
    /// D-RECORD-SPELLING, read as `record`. `struct` is not reserved, so a
    /// field or local may be named it.
    pub(super) fn at_struct(&self) -> bool {
        self.at_word("struct")
            && self.nth(1) == Some(TokenKind::Ident)
            && !self.nth_term(1)
            && !is_reserved(self.nth_text(1))
    }

    /// Reports D-RECORD-SPELLING at the current `struct`.
    pub(super) fn record_spelling(&mut self) {
        let (start, end) = self.cur_range();
        let span = self.span(start, end);
        let d = Diagnostic::from_catalog(
            Code::RecordSpelling,
            span.clone(),
            &[("name", self.nth_text(1))],
        )
        .expect("08's template")
        .with_fix(span, "struct", "record")
        .expect("D-RECORD-SPELLING is fixable");
        self.coded(d);
    }

    /// At a test statement's start: `sram` then a string on the same line,
    /// the save-loading statement's spelling before rulings ▸ Twenty-ninth
    /// round 6. `sram` is otherwise an ordinary name.
    pub(super) fn at_sav_spelling(&self) -> bool {
        self.at_word("sram") && self.nth(1) == Some(TokenKind::String) && !self.nth_term(1)
    }

    /// Reports D-SAV-SPELLING at the current `sram`; the statement then
    /// parses as `sav`.
    pub(super) fn sav_spelling(&mut self) {
        let (start, end) = self.cur_range();
        let span = self.span(start, end);
        let d = Diagnostic::from_catalog(Code::SavSpelling, span.clone(), &[])
            .expect("08's template")
            .with_fix(span, "sram", "sav")
            .expect("D-SAV-SPELLING is fixable");
        self.coded(d);
    }

    /// After `is`, the variant just taken was a bare name, `x is Fire`:
    /// D-BARE-MEMBER at it, with the fix that writes its dot. The tree keeps
    /// the name as the variant, so the checker reads it as `.Fire`.
    pub(super) fn bare_variant_after_is(&mut self) {
        let (start, end) = self.prev_range(1);
        let name = &self.src[start..end];
        let d = Diagnostic::from_catalog_also(
            Code::BareMember,
            self.span(start, end),
            &[("name", name)],
        )
        .expect("08's second wording")
        .with_fix(self.span(start, start), "", ".")
        .expect("D-BARE-MEMBER is fixable");
        self.coded(d);
    }
}
