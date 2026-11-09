//! The text rendering `ldh check` prints.
//!
//! The format is the one spike S6 put in front of agents
//! (`spikes/s6/diagnostics.md` ▸ Rendering), with notes added:
//!
//! ```text
//! FILE:LINE:COL in ITEM: SEVERITY[CODE]: MESSAGE
//!   remedy: REMEDY
//!   note: FILE:LINE:COL: LABEL
//!   fix: FILE:LINE:COL → "REPLACEMENT"
//! ```
//!
//! ` in ITEM` appears only when the item is known, and each indented line
//! only when there is something to say. The bytes depend only on the
//! diagnostic and the [`Color`] asked for, never on where they are written.

use crate::code::Severity;
use crate::diagnostic::Diagnostic;
use crate::span::Span;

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
    let mut out = position(&d.primary);
    if let Some(item) = &d.item {
        out.push_str(" in ");
        out.push_str(item);
    }
    let label = format!("{}[{}]", d.severity.word(), d.code.name());
    let label = match color {
        Color::Never => label,
        Color::Always => format!("{}{label}{RESET}", style(d.severity)),
    };
    out.push_str(&format!(": {label}: {}\n", d.message));
    if let Some(remedy) = &d.remedy {
        out.push_str(&format!("  remedy: {remedy}\n"));
    }
    for note in &d.secondary {
        out.push_str(&format!(
            "  note: {}: {}\n",
            position(&note.span),
            note.message
        ));
    }
    for edit in &d.fixes {
        out.push_str(&format!(
            "  fix: {} → {:?}\n",
            position(&edit.span),
            edit.replacement
        ));
    }
    out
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
    format!("{}:{}:{}", span.file, span.line, span.col)
}

/// Every diagnostic in order, each rendered by [`render`].
pub fn render_all(diagnostics: &[Diagnostic], color: Color) -> String {
    diagnostics.iter().map(|d| render(d, color)).collect()
}
