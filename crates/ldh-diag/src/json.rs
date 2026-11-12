//! The JSON rendering behind `--json`: a stable, typed structure.
//!
//! One diagnostic is an object with these keys, always present, in this
//! order: `code`, `severity`, `fixable` (true when `fixes` is not empty, so
//! `ldh fix` will apply it; never true for a code 08 marks unfixable),
//! `item` (string or null), `message`, `remedy` (string or null), `primary`
//! (a span), `secondary` (a list of `{span, message}`) and `fixes` (a list
//! of `{span, replacement}`: replace the span's bytes with the replacement;
//! an empty replacement deletes and an empty span inserts). One key more,
//! `suggestions`, in the form of `fixes`, is present only when the
//! diagnostic carries one: edits that change behavior, which `ldh fix`
//! applies only with `--only CODE` (08 ▸ Style guide 5), so they leave
//! `fixable` false. `severity` is
//! the diagnostic's own, after any promotion, so a denied warning reports as
//! an error.
//!
//! A span is `{file, start, end, line, col}`: `file` is the path as the user
//! named it; `start` and `end` are byte offsets into the file's UTF-8 text,
//! `end` one past the last byte, so `start == end` is an empty span; `line`
//! and `col` are where the span starts, both counting from 1, `col` in
//! characters (Unicode scalar values), not bytes. A span has no end line or
//! column; `end` is the only end it carries.
//!
//! A report groups diagnostics by severity under `errors`, `warnings` and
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
    #[serde(skip_serializing_if = "<[Edit]>::is_empty")]
    pub suggestions: &'a [Edit],
}

impl<'a> From<&'a Diagnostic> for JsonDiagnostic<'a> {
    fn from(d: &'a Diagnostic) -> Self {
        d.debug_assert_fixable();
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
            suggestions: &d.suggestions,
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
