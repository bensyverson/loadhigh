//! The text rendering `ldh check` prints.
//!
//! The format is the one spike S6 put in front of agents
//! (`fixtures/diagnostics/s6/diagnostics.md` ▸ Rendering and ▸ The ten programs,
//! rendered), with notes added:
//!
//! ```text
//! FILE:LINE:COL in ITEM: SEVERITY[CODE]: MESSAGE
//!   remedy: REMEDY
//!   note: FILE:LINE:COL: LABEL
//!   fix: EDIT; EDIT
//!   suggestion: EDIT
//! ```
//!
//! A `suggestion:` line is an edit that changes behavior, applied only with
//! `ldh fix --all` (08 ▸ Style guide 5); its edits take the forms below, as
//! a fix's do.
//!
//! ` in ITEM` appears only when the item is known, and each indented line
//! only when there is something to say. Every edit of a fix shares the one
//! `fix:` line, joined by `; `, each in one of three forms:
//!
//! - `FILE:LINE OLD → NEW`, a replacement (S6: `01.ldh:8 task → proc`);
//! - `FILE:LINE delete OLD`, a deletion (S6: `01.ldh:15 delete await`);
//! - `FILE:LINE:COL insert NEW`, an insertion. S6 shows none; with no old
//!   text to place it, the column does.
//!
//! Each diagnostic is one line plus its indented lines, so a line break in
//! any text it prints (a message, an item, an edit's old text) prints as the
//! two characters `\n` (`\r` for a carriage return), as S6 prints
//! `09.ldh:12 }\n    else → } else`. Nothing else is escaped or quoted, so
//! the text form is for reading; `--json` ([`crate::json`]) is exact.
//!
//! The bytes depend only on the diagnostic and the [`Color`] asked for, never
//! on where they are written.

use std::borrow::Cow;

use crate::code::Severity;
use crate::diagnostic::Diagnostic;
use crate::span::{Edit, Span};

/// Whether to color the severity label with ANSI escapes. LoadHigh never
/// guesses from the terminal: color is off unless the caller asks
/// (`--color`, 07 ▸ Verbs).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Color {
    #[default]
    Never,
    Always,
}

/// One diagnostic as text, ending in a newline.
pub fn render(diagnostic: &Diagnostic, color: Color) -> String {
    let d = diagnostic;
    d.debug_assert_fixable();
    let mut out = position(&d.primary);
    if let Some(item) = &d.item {
        out.push_str(" in ");
        out.push_str(&one_line(item));
    }
    let label = format!("{}[{}]", d.severity.word(), d.code.name());
    let label = match color {
        Color::Never => label,
        Color::Always => format!("{}{label}{RESET}", style(d.severity)),
    };
    out.push_str(&format!(": {label}: {}\n", one_line(&d.message)));
    if let Some(remedy) = &d.remedy {
        out.push_str(&format!("  remedy: {}\n", one_line(remedy)));
    }
    for note in &d.secondary {
        out.push_str(&format!(
            "  note: {}: {}\n",
            position(&note.span),
            one_line(&note.message)
        ));
    }
    if !d.fixes.is_empty() {
        let edits: Vec<String> = d.fixes.iter().map(edit).collect();
        out.push_str(&format!("  fix: {}\n", edits.join("; ")));
    }
    if !d.suggestions.is_empty() {
        let edits: Vec<String> = d.suggestions.iter().map(edit).collect();
        out.push_str(&format!("  suggestion: {}\n", edits.join("; ")));
    }
    out
}

/// One edit of a `fix:` line, in S6's form. Trailing whitespace of the
/// edit's text is not shown: an edit that takes a word's following space
/// with it (`await `) would otherwise end the line, or meet the `; ` that
/// joins edits, with a space no reader can see; `--json` keeps it exactly.
/// `ldh fix` prints its report's edits in this form too.
pub fn edit(edit: &Edit) -> String {
    let at = &edit.span;
    let (old, new) = (one_line(&edit.old), one_line(&edit.replacement));
    let file = one_line(&at.file);
    let shown = if old.is_empty() {
        format!("{file}:{}:{} insert {new}", at.line, at.col)
    } else if new.is_empty() {
        format!("{file}:{} delete {old}", at.line)
    } else {
        format!("{file}:{} {old} → {new}", at.line)
    };
    shown.trim_end().to_owned()
}

/// `text` with each line break written as an escape, so it stays on one line.
fn one_line(text: &str) -> Cow<'_, str> {
    if !text.contains(['\n', '\r']) {
        return Cow::Borrowed(text);
    }
    Cow::Owned(text.replace('\n', "\\n").replace('\r', "\\r"))
}

const RESET: &str = "\u{1b}[0m";

/// The ANSI style of a severity's label: bold, in red, yellow or cyan.
fn style(severity: Severity) -> &'static str {
    match severity {
        Severity::Error => "\u{1b}[1;31m",
        Severity::Warning => "\u{1b}[1;33m",
        Severity::Lint => "\u{1b}[1;36m",
    }
}

fn position(span: &Span) -> String {
    format!("{}:{}:{}", one_line(&span.file), span.line, span.col)
}

/// Every diagnostic in order, each rendered by [`render`].
pub fn render_all(diagnostics: &[Diagnostic], color: Color) -> String {
    diagnostics.iter().map(|d| render(d, color)).collect()
}
