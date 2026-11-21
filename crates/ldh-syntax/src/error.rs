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
        format!("`{}`", escape_text(found))
    } else if at_eof {
        "end of input".to_owned()
    } else {
        "end of line".to_owned()
    }
}

/// D-SYNTAX: `found` (as [`found_text`] reads it) where the parser wanted
/// `expected`, the remedy naming `help`, the `ldh help` page for the
/// construct being parsed (`ldh help scripts`, or the primer, `ldh help`).
pub(crate) fn unexpected(span: Span, found: &str, expected: &str, help: &str) -> Diagnostic {
    Diagnostic::from_catalog(
        Code::Syntax,
        span,
        &[("found", found), ("expected", expected), ("help", help)],
    )
    .expect("08's template")
}

/// D-SYNTAX for text that did not lex, `found` being its source text: a
/// string's or a character's fault is `ldh help text`'s to show.
pub(crate) fn lex_error(span: Span, found: &str, kind: LexErrorKind) -> Diagnostic {
    let help = match kind {
        LexErrorKind::UnknownCharacter => "ldh help",
        _ => "ldh help text",
    };
    unexpected(span, &found_text(found, false), lex_expected(kind), help)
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
            "a string whose escapes are \\\" \\\\ \\n \\{ \\} \\u{hex} and \\g{name}"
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
        Span {
            file: file.to_owned(),
            start,
            end,
            line: (line + 1) as u32,
            col: column(source, self.starts[line], start),
        }
    }
}

/// The 1-based character column of byte `start`, on the line that begins
/// at byte `line_start`. A leading byte-order mark takes no column, as no
/// editor shows one (rulings ▸ Twenty-eighth round 3).
pub(crate) fn column(source: &str, line_start: usize, start: usize) -> u32 {
    let from = if line_start == 0 && source.starts_with(crate::lexer::BOM) {
        crate::lexer::BOM.len().min(start)
    } else {
        line_start
    };
    (source[from..start].chars().count() + 1) as u32
}

/// `text` with every character that does not print written as an escape:
/// `\n`, `\r` and `\t` by name, any other control, format or non-space
/// blank as `\u{…}`, so a message never carries an invisible character
/// (rulings ▸ Twenty-eighth round 3).
pub(crate) fn escape_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if !prints(c) => out.push_str(&format!("\\u{{{:x}}}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

/// Whether `c` shows as a visible mark or a plain space: not a control, a
/// format character (Unicode's Cf, listed here, as Python's `unicodedata`
/// gives it), a line or paragraph separator, or a blank other
/// than the space.
fn prints(c: char) -> bool {
    let format = matches!(
        c,
        '\u{ad}'
            | '\u{600}'..='\u{605}'
            | '\u{61c}'
            | '\u{6dd}'
            | '\u{70f}'
            | '\u{890}'..='\u{891}'
            | '\u{8e2}'
            | '\u{180e}'
            | '\u{200b}'..='\u{200f}'
            | '\u{2028}'..='\u{202e}'
            | '\u{2060}'..='\u{2064}'
            | '\u{2066}'..='\u{206f}'
            | '\u{feff}'
            | '\u{fff9}'..='\u{fffb}'
            | '\u{110bd}'
            | '\u{110cd}'
            | '\u{13430}'..='\u{1343f}'
            | '\u{1bca0}'..='\u{1bca3}'
            | '\u{1d173}'..='\u{1d17a}'
            | '\u{e0001}'
            | '\u{e0020}'..='\u{e007f}'
    );
    !(c.is_control() || format || (c.is_whitespace() && c != ' '))
}
