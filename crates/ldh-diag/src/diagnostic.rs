//! One finding: what went wrong, where, and what to do about it.

use crate::code::{Code, Severity};
use crate::span::{Edit, Label, Span};
use crate::template::{MissingArg, fill};

/// One diagnostic, as every front-end crate reports it. Plain data: build it
/// with [`Diagnostic::new`] or [`Diagnostic::from_catalog`], refine it with
/// the `with_*` methods, and render it with [`crate::text`] or
/// [`crate::json`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub code: Code,
    /// Starts as the code's default; a deny flag may promote it.
    pub severity: Severity,
    /// The enclosing item, innermost last (`actor Hero, handler on hit
    /// Slime`), because agents navigate by item name (08 ▸ Style guide 6).
    pub item: Option<String>,
    pub primary: Span,
    pub secondary: Vec<Label>,
    pub message: String,
    pub remedy: Option<String>,
    /// The edits `ldh fix` applies; empty when there is no machine fix.
    pub fixes: Vec<Edit>,
}

/// Why [`Diagnostic::from_catalog`] could not render a code's wording.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TemplateError {
    /// The template names a hole the arguments do not fill.
    MissingArg { code: Code, name: String },
}

impl Diagnostic {
    /// A diagnostic with the code's default severity, the given message, and
    /// no remedy, item, notes or fixes.
    pub fn new(code: Code, primary: Span, message: impl Into<String>) -> Self {
        Diagnostic {
            code,
            severity: code.severity(),
            item: None,
            primary,
            secondary: Vec::new(),
            message: message.into(),
            remedy: None,
            fixes: Vec::new(),
        }
    }

    /// A diagnostic whose message and remedy are 08's wording for `code`,
    /// with `args` filling the templates' holes.
    pub fn from_catalog(
        code: Code,
        primary: Span,
        args: &[(&str, &str)],
    ) -> Result<Self, TemplateError> {
        let missing = |MissingArg(name)| TemplateError::MissingArg { code, name };
        let message = fill(code.message_template(), args).map_err(missing)?;
        let remedy = fill(code.remedy_template(), args).map_err(missing)?;
        Ok(Diagnostic {
            remedy: Some(remedy),
            ..Diagnostic::new(code, primary, message)
        })
    }

    pub fn with_remedy(mut self, remedy: impl Into<String>) -> Self {
        self.remedy = Some(remedy.into());
        self
    }

    pub fn with_item(mut self, item: impl Into<String>) -> Self {
        self.item = Some(item.into());
        self
    }

    pub fn with_label(mut self, span: Span, message: impl Into<String>) -> Self {
        self.secondary.push(Label {
            span,
            message: message.into(),
        });
        self
    }

    pub fn with_fix(mut self, span: Span, replacement: impl Into<String>) -> Self {
        self.fixes.push(Edit {
            span,
            replacement: replacement.into(),
        });
        self
    }
}
