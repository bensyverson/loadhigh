//! Syntax errors: a coded [`Diagnostic`] where 08 has a code for the
//! mistake, else a plain parse error, since 08 has no code for "unexpected
//! token" (reported to the integrator: such errors cannot yet be
//! `Diagnostic`s).

use ldh_diag::{Code, Diagnostic, Span};

use crate::token::LexErrorKind;

/// One syntax error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SyntaxError {
    /// A mistake 08 names, with its code and, where 08 marks it fixable,
    /// its fix.
    Coded(Box<Diagnostic>),
    /// A token or character the grammar does not allow there.
    Plain(PlainError),
}

/// An error 08 has no code for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlainError {
    pub span: Span,
    pub kind: PlainErrorKind,
    /// The source text of the offending token; empty at a line's end or the
    /// file's end.
    pub found: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlainErrorKind {
    /// The parser wanted `expected` and found something else.
    Unexpected { expected: &'static str },
    /// The text did not lex.
    Lex(LexErrorKind),
    /// The input nests deeper than the parser goes: brackets, blocks,
    /// operators or chains more than `limit` levels deep. No program needs
    /// that many, and a tree that deep would overflow the stack of every
    /// pass that walks it.
    TooDeep { limit: usize },
}

impl SyntaxError {
    pub fn span(&self) -> &Span {
        match self {
            SyntaxError::Coded(d) => &d.primary,
            SyntaxError::Plain(p) => &p.span,
        }
    }

    pub fn line(&self) -> u32 {
        self.span().line
    }

    pub fn col(&self) -> u32 {
        self.span().col
    }

    /// The code, for a coded error.
    pub fn code(&self) -> Option<Code> {
        match self {
            SyntaxError::Coded(d) => Some(d.code),
            SyntaxError::Plain(_) => None,
        }
    }

    /// The offending token's text, for a plain error.
    pub fn found(&self) -> Option<&str> {
        match self {
            SyntaxError::Coded(_) => None,
            SyntaxError::Plain(p) => Some(&p.found),
        }
    }

    /// A one-line message: the code and 08's wording, or what was expected.
    pub fn text(&self) -> String {
        match self {
            SyntaxError::Coded(d) => format!("{}: {}", d.code.name(), d.message),
            SyntaxError::Plain(p) => {
                let found = if p.found.is_empty() {
                    "end of line".to_owned()
                } else {
                    format!("`{}`", p.found)
                };
                match p.kind {
                    PlainErrorKind::Unexpected { expected } => {
                        format!("unexpected {found}; expected {expected}")
                    }
                    PlainErrorKind::Lex(kind) => {
                        format!("{found} does not lex: {}", lex_reason(kind))
                    }
                    PlainErrorKind::TooDeep { limit } => {
                        format!("{found} nests too deeply: the limit is {limit} levels")
                    }
                }
            }
        }
    }
}

fn lex_reason(kind: LexErrorKind) -> &'static str {
    match kind {
        LexErrorKind::BadEscape => "a string's escapes are \\\" \\\\ \\n \\u{hex} and \\g{name}",
        LexErrorKind::UnterminatedString => "the string has no closing quote on its line",
        LexErrorKind::UnterminatedRawString => "the raw string has no closing \"\"\"",
        LexErrorKind::BadChar => "a character literal is 'c' or '\\c'",
        LexErrorKind::UnknownCharacter => "no token starts with this character",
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
