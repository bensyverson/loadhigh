//! Syntax errors: every one is an [`ldh_diag::Diagnostic`] (rulings ▸
//! Twenty-third round 4). A mistake 08 names gets its code; a token or text
//! the grammar does not allow is D-SYNTAX, `unexpected X; expected Y`; input
//! nested past the parser's limits is D-NESTING-TOO-DEEP.

use ldh_diag::{Code, Diagnostic, Span};

use crate::token::LexErrorKind;

/// How the offending text reads in a message: the token in backticks, or
/// `end of line` at a line's end and `end of input` at the file's.
pub(crate) fn found_text(found: &str, at_eof: bool) -> String {
    if !found.is_empty() {
        format!("`{found}`")
    } else if at_eof {
        "end of input".to_owned()
    } else {
        "end of line".to_owned()
    }
}

/// D-SYNTAX: `found` (as [`found_text`] reads it) where the parser wanted
/// `expected`.
pub(crate) fn unexpected(span: Span, found: &str, expected: &str) -> Diagnostic {
    Diagnostic::from_catalog(
        Code::Syntax,
        span,
        &[("found", found), ("expected", expected)],
    )
    .expect("08's template")
}

/// D-SYNTAX for text that did not lex, `found` being its source text.
pub(crate) fn lex_error(span: Span, found: &str, kind: LexErrorKind) -> Diagnostic {
    unexpected(span, &found_text(found, false), lex_expected(kind))
}

/// D-NESTING-TOO-DEEP at `found` (as [`found_text`] reads it): the input
/// passed `limit` levels.
pub(crate) fn too_deep(span: Span, found: &str, limit: usize) -> Diagnostic {
    Diagnostic::from_catalog(
        Code::NestingTooDeep,
        span,
        &[("found", found), ("limit", &limit.to_string())],
    )
    .expect("08's template")
}

/// What would have lexed, for each way text fails to.
fn lex_expected(kind: LexErrorKind) -> &'static str {
    match kind {
        LexErrorKind::BadEscape => {
            "a string whose escapes are \\\" \\\\ \\n \\u{hex} and \\g{name}"
        }
        LexErrorKind::UnterminatedString => "a closing quote on the string's line",
        LexErrorKind::UnterminatedRawString => "a closing \"\"\"",
        LexErrorKind::BadChar => "a character literal, 'c' or '\\c'",
        LexErrorKind::UnknownCharacter => "a token; no token starts with this character",
    }
}

/// Byte offsets to 1-based lines and character columns (ldh-diag's Span).
pub(crate) struct LineIndex {
    starts: Vec<usize>,
}

impl LineIndex {
    pub fn new(source: &str) -> Self {
        let mut starts = vec![0];
        starts.extend(source.match_indices('\n').map(|(i, _)| i + 1));
        LineIndex { starts }
    }

    pub fn span(&self, file: &str, source: &str, start: usize, end: usize) -> Span {
        let line = self.starts.partition_point(|&s| s <= start) - 1;
        let col = source[self.starts[line]..start].chars().count() + 1;
        Span {
            file: file.to_owned(),
            start,
            end,
            line: (line + 1) as u32,
            col: col as u32,
        }
    }
}
