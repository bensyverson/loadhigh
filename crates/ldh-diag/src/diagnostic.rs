//! One finding: what went wrong, where, and what to do about it.

use crate::code::{Code, Fixability, Severity};
use crate::span::{Edit, Label, Span};
use crate::template::{FillError, check_args, fill_marking};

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
    /// [`Diagnostic::with_fix`] checks each edit; one set here directly on a
    /// code whose [`Code::fixability`] is `Never` is a bug, which rendering
    /// asserts against in debug builds.
    pub fixes: Vec<Edit>,
    /// Edits that change behavior, which `ldh fix` applies only with
    /// `--all` (08 ▸ Style guide 5; rulings ▸ Hundred-ninth round 4): a
    /// choice the author confirms, never an automatic fix, so they do not
    /// make the diagnostic `fixable`. Checked as a fix's are, by [`Diagnostic::with_suggestion`].
    pub suggestions: Vec<Edit>,
}

/// Why [`Diagnostic::from_catalog`] could not render a code's wording: a
/// [`FillError`] from the code's message or remedy, with the code. An
/// argument is unused only when neither template names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TemplateError {
    /// A template names a hole the arguments do not fill.
    MissingArg { code: Code, name: String },
    /// An argument fills no hole in the message or the remedy.
    UnusedArg { code: Code, name: String },
    /// Two arguments give the same name.
    DuplicateArg { code: Code, name: String },
    /// A template holds a misspelled hole (`{Task}`); 08's wording is
    /// byte-checked, so this means the catalog itself is wrong.
    MalformedHole { code: Code, hole: String },
    /// [`Diagnostic::from_catalog_also`] on a code whose row has no second
    /// wording.
    NoSecondTemplate { code: Code },
}

impl TemplateError {
    fn new(code: Code, error: FillError) -> Self {
        match error {
            FillError::MissingArg(name) => TemplateError::MissingArg { code, name },
            FillError::UnusedArg(name) => TemplateError::UnusedArg { code, name },
            FillError::DuplicateArg(name) => TemplateError::DuplicateArg { code, name },
            FillError::MalformedHole(hole) => TemplateError::MalformedHole { code, hole },
        }
    }
}

/// Why [`Diagnostic::with_fix`] refused an edit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FixError {
    /// 08 marks the code's remedy as needing the author's judgment
    /// ([`Fixability::Never`]), so `ldh fix` must not apply anything.
    NeverFixable { code: Code },
    /// The old text is not as many bytes as the span it replaces.
    OldTextLength { span_bytes: usize, old_bytes: usize },
    /// The edit inserts nothing where it deletes nothing.
    NoChange,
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
            suggestions: Vec::new(),
        }
    }

    /// A diagnostic whose message and remedy are 08's wording for `code`,
    /// with `args` filling the templates' holes. Every argument must fill a
    /// hole in the message or the remedy, and no name may repeat.
    pub fn from_catalog(
        code: Code,
        primary: Span,
        args: &[(&str, &str)],
    ) -> Result<Self, TemplateError> {
        Self::from_templates(code, code.message_template(), primary, args)
    }

    /// As [`Diagnostic::from_catalog`], with the row's second message
    /// wording, the one 08 gives after "also" (D-EXCLUSIVITY's written actor,
    /// D-UNKNOWN-NAME with no nearest name); the remedy is the row's one.
    pub fn from_catalog_also(
        code: Code,
        primary: Span,
        args: &[(&str, &str)],
    ) -> Result<Self, TemplateError> {
        Self::from_catalog_alternative(code, 0, primary, args)
    }

    /// As [`Diagnostic::from_catalog_also`], with 08's further wording `n`
    /// (0 is the second wording, 1 the third).
    pub fn from_catalog_alternative(
        code: Code,
        n: usize,
        primary: Span,
        args: &[(&str, &str)],
    ) -> Result<Self, TemplateError> {
        let message = code
            .also_templates()
            .get(n)
            .ok_or(TemplateError::NoSecondTemplate { code })?;
        Self::from_templates(code, message, primary, args)
    }

    fn from_templates(
        code: Code,
        message_template: &str,
        primary: Span,
        args: &[(&str, &str)],
    ) -> Result<Self, TemplateError> {
        let error = |e| TemplateError::new(code, e);
        let mut used = vec![false; args.len()];
        let message = fill_marking(message_template, args, &mut used).map_err(error)?;
        let remedy = fill_marking(code.remedy_template(), args, &mut used).map_err(error)?;
        check_args(args, &used).map_err(error)?;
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

    /// Adds an edit that replaces `old`, the text `span` covers, with
    /// `replacement`. An empty `old` (and empty span) inserts; an empty
    /// `replacement` deletes. Refused for a code 08 never fixes, for old
    /// text that does not fit its span, and for an edit that changes nothing.
    pub fn with_fix(
        mut self,
        span: Span,
        old: impl Into<String>,
        replacement: impl Into<String>,
    ) -> Result<Self, FixError> {
        let edit = self.checked_edit(span, old.into(), replacement.into())?;
        self.fixes.push(edit);
        Ok(self)
    }

    /// Adds a suggestion: an edit as [`Diagnostic::with_fix`] takes one,
    /// refused for the same reasons, that changes behavior and so is applied
    /// only on request.
    pub fn with_suggestion(
        mut self,
        span: Span,
        old: impl Into<String>,
        replacement: impl Into<String>,
    ) -> Result<Self, FixError> {
        let edit = self.checked_edit(span, old.into(), replacement.into())?;
        self.suggestions.push(edit);
        Ok(self)
    }

    /// The edit replacing `old`, the text `span` covers, with
    /// `replacement`, if this code may carry one and the edit is sound.
    fn checked_edit(&self, span: Span, old: String, replacement: String) -> Result<Edit, FixError> {
        if self.code.fixability() == Fixability::Never {
            return Err(FixError::NeverFixable { code: self.code });
        }
        let span_bytes = span.end.saturating_sub(span.start);
        if old.len() != span_bytes {
            return Err(FixError::OldTextLength {
                span_bytes,
                old_bytes: old.len(),
            });
        }
        if old.is_empty() && replacement.is_empty() {
            return Err(FixError::NoChange);
        }
        Ok(Edit {
            span,
            old,
            replacement,
        })
    }

    /// Asserts, in debug builds, what [`Diagnostic::with_fix`] guarantees
    /// but the public `fixes` field cannot: a never-fixable code has none.
    pub(crate) fn debug_assert_fixable(&self) {
        debug_assert!(
            (self.fixes.is_empty() && self.suggestions.is_empty())
                || self.code.fixability() != Fixability::Never,
            "{} is never fixable, but carries a fix or a suggestion",
            self.code.name()
        );
    }
}
