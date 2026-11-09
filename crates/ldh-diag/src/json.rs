//! The JSON rendering behind `--json`: a stable, typed structure.
//!
//! One diagnostic is an object with these keys, always present, in this
//! order: `code`, `severity`, `fixable` (true when `fixes` is not empty, so
//! `ldh fix` will apply it), `item` (string or null), `message`, `remedy`
//! (string or null), `primary` (a span), `secondary` (a list of `{span,
//! message}`) and `fixes` (a list of `{span, replacement}`). A span is
//! `{file, start, end, line, col}`. `severity` is the diagnostic's own, after
//! any promotion, so a denied warning reports as an error. A
//! report groups diagnostics by severity under `errors`, `warnings` and
//! `lints`, so warnings sit in `warnings` (08 ▸ Style guide 7).

use serde::Serialize;

use crate::code::{Code, Severity};
use crate::diagnostic::Diagnostic;
use crate::span::{Edit, Label, Span};

/// One diagnostic as `--json` writes it. Field order is the key order.
#[derive(Serialize)]
pub struct JsonDiagnostic<'a> {
    pub code: Code,
    pub severity: Severity,
    pub fixable: bool,
    pub item: Option<&'a str>,
    pub message: &'a str,
    pub remedy: Option<&'a str>,
    pub primary: &'a Span,
    pub secondary: &'a [Label],
    pub fixes: &'a [Edit],
}

impl<'a> From<&'a Diagnostic> for JsonDiagnostic<'a> {
    fn from(d: &'a Diagnostic) -> Self {
        JsonDiagnostic {
            code: d.code,
            severity: d.severity,
            fixable: !d.fixes.is_empty(),
            item: d.item.as_deref(),
            message: &d.message,
            remedy: d.remedy.as_deref(),
            primary: &d.primary,
            secondary: &d.secondary,
            fixes: &d.fixes,
        }
    }
}

/// A set of diagnostics as `--json` writes it, grouped by severity.
#[derive(Serialize)]
pub struct JsonReport<'a> {
    pub errors: Vec<JsonDiagnostic<'a>>,
    pub warnings: Vec<JsonDiagnostic<'a>>,
    pub lints: Vec<JsonDiagnostic<'a>>,
}

impl<'a> JsonReport<'a> {
    pub fn new(diagnostics: &'a [Diagnostic]) -> Self {
        let of = |severity| {
            diagnostics
                .iter()
                .filter(|d| d.severity == severity)
                .map(JsonDiagnostic::from)
                .collect()
        };
        JsonReport {
            errors: of(Severity::Error),
            warnings: of(Severity::Warning),
            lints: of(Severity::Lint),
        }
    }
}

/// One diagnostic as a JSON object, on one line, with no trailing newline.
pub fn render(diagnostic: &Diagnostic) -> String {
    to_line(&JsonDiagnostic::from(diagnostic))
}

/// A report: `{"errors": […], "warnings": […], "lints": […]}`, each list in
/// the order given, on one line, with no trailing newline.
pub fn render_report(diagnostics: &[Diagnostic]) -> String {
    to_line(&JsonReport::new(diagnostics))
}

fn to_line(value: &impl Serialize) -> String {
    // Serializing borrowed strings, integers and string-keyed structs cannot
    // fail; an error here is a bug in this module.
    serde_json::to_string(value).expect("diagnostics serialize to JSON")
}
