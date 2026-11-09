//! Where a diagnostic points, and the edits a fix makes.

use serde::Serialize;

/// A range of bytes in one source file, with the line and column where it
/// starts. Lines and columns count from 1; a column counts characters
/// (Unicode scalar values), not bytes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Span {
    /// The file's path as the user named it (relative to the game directory).
    pub file: String,
    /// The byte offset of the first byte.
    pub start: usize,
    /// The byte offset one past the last byte.
    pub end: usize,
    pub line: u32,
    pub col: u32,
}

/// A secondary span with a word on why it matters (a `note`, 08 ▸ Style
/// guide 8: context attached to a diagnostic, with no code of its own).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Label {
    pub span: Span,
    pub message: String,
}

/// A machine-applicable text replacement: `ldh fix` replaces the bytes of
/// `span`, which hold `old`, with `replacement` (08 ▸ Style guide 5). An
/// empty replacement deletes; an empty span (and empty `old`) inserts.
/// Build one with [`crate::Diagnostic::with_fix`], which checks that `old`
/// fits the span.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Edit {
    pub span: Span,
    /// The source text the span covers, carried so the text rendering can
    /// print `old → new` as S6 does without reading the file. `--json`
    /// leaves it out: 08 ▸ Style guide 5 puts range and replacement there.
    #[serde(skip)]
    pub old: String,
    pub replacement: String,
}
