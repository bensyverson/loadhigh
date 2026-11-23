//! The elaborator's sink: defects, diagnostics, spans and the side tables
//! (`record`, `resolved`), and the report for a form past the depth limit.

use ldh_diag::{Code, Diagnostic};
use ldh_ir::ast::{Origin, Span};

use crate::ty::Ty;

use super::super::resolve::Res;
use super::{Defect, Elab, Reported, Val, Work};

impl<'a> Elab<'a, '_> {
    /// Records a checker defect at `origin`.
    /// A quiet pass drops it: the loud pass meets the same construct.
    pub fn defect(&mut self, origin: Origin, what: String) -> Reported {
        if !self.quiet {
            self.out.defects.push(Defect { origin, what });
        }
        Reported::issued()
    }

    /// Reports `d`, naming the item, unless the sink is quiet.
    pub fn report(&mut self, d: Diagnostic) -> Reported {
        if !self.quiet {
            let d = if self.label.is_empty() {
                d
            } else {
                d.with_item(self.label.clone())
            };
            let key = format!("{:?}", (&d.code, &d.primary, &d.message, &d.remedy));
            if self.out.seen.insert(key) {
                self.out.diags.push(d);
            }
        }
        Reported::issued()
    }

    /// `code` over `span` with 08's first wording.
    pub fn catalog(&self, code: Code, origin: Origin, args: &[(&str, &str)]) -> Diagnostic {
        Diagnostic::from_catalog(code, self.span(origin.file.0, origin.span), args)
            .expect("08's template, filled with its holes")
    }

    /// As [`Self::catalog`], with 08's second wording.
    pub fn catalog_also(&self, code: Code, origin: Origin, args: &[(&str, &str)]) -> Diagnostic {
        Diagnostic::from_catalog_also(code, self.span(origin.file.0, origin.span), args)
            .expect("08's second template, filled with its holes")
    }

    pub fn span(&self, file: u32, s: Span) -> ldh_diag::Span {
        self.files[file as usize].span(s.start as usize, s.end as usize)
    }

    /// `d` with the suggestion that writes `new` for the source at
    /// `origin`, or `d` as it is where the edit is refused.
    pub fn suggesting(&self, d: Diagnostic, origin: Origin, new: &str) -> Diagnostic {
        let src = self.files[origin.file.0 as usize].source();
        let old = &src[origin.span.start as usize..origin.span.end as usize];
        d.clone()
            .with_suggestion(self.span(origin.file.0, origin.span), old, new)
            .unwrap_or(d)
    }

    /// The source text at `origin`, trimmed.
    pub fn text(&self, origin: Origin) -> &'a str {
        let src = self.files[origin.file.0 as usize].source();
        src[origin.span.start as usize..origin.span.end as usize].trim()
    }

    /// Records `work` as the type of the CST node at `origin`.
    pub fn record(&mut self, origin: Origin, work: &Work) {
        if self.quiet {
            return;
        }
        if let Some(key) = origin.cst_key() {
            let ty = match work {
                Work::Known(t) => self.decls.old(t),
                Work::IntLit(v) => Ty::IntLit(*v),
                Work::FixedLit => Ty::FixedLit,
                // An `if` of literals is recorded again once its context
                // types it (if_expr.rs ▸ fit_pending).
                Work::NoneLit | Work::LiteralIf | Work::Unknown => Ty::Unknown,
            };
            self.out.expr_types.insert(key, ty);
        }
    }

    /// Records the resolution of the name at `origin`.
    pub fn resolved(&mut self, origin: Origin, res: Res) {
        if self.quiet {
            return;
        }
        if let (Some(key), Some(entry)) = (origin.cst_key(), res.entry()) {
            self.out.resolutions.insert(key, entry);
        }
    }

    /// D-NESTING-TOO-DEEP at an expression past the desugarer's depth
    /// limit, once per item, as ldh-syntax reports its own limits (02 ▸
    /// Nesting limits; rulings ▸ Forty-ninth round 16, question 292): an
    /// expression nested deeper is not typed, so it is refused rather than
    /// passed unchecked.
    #[inline(never)]
    pub(super) fn too_deep(&mut self, origin: Origin) -> Val {
        if self.too_deep_reported {
            return Val::unknown(origin, Reported::issued());
        }
        // A quiet pass drops the diagnostic, so it marks nothing reported
        // (review rv44): the loud pass after it reports it.
        self.too_deep_reported = !self.quiet;
        let rest = &self.files[origin.file.0 as usize].source()[origin.span.start as usize..];
        let ident = rest
            .find(|c: char| !(c.is_alphanumeric() || c == '_'))
            .unwrap_or(rest.len());
        let len = if ident > 0 {
            ident
        } else {
            rest.chars().next().map_or(0, char::len_utf8)
        };
        let at = Origin {
            span: Span {
                start: origin.span.start,
                end: origin.span.start + len as u32,
            },
            ..origin
        };
        let limit = crate::expr::MAX_EXPR_DEPTH.to_string();
        let d = self.catalog(
            Code::NestingTooDeep,
            at,
            &[("found", &rest[..len]), ("limit", &limit)],
        );
        let why = self.report(d);
        Val::unknown(origin, why)
    }
}
