//! Checks of an expression's typed parts, moved here from the walk over
//! the CST (design part 12 ▸ Where the checks no judge owns live; question
//! 428 (c)), each with the walk's wording and span and reported as a moved
//! check is (moved_checks.rs ▸ report_moved).

use ldh_ir::ast::Origin;

use super::Elab;

impl<'a> Elab<'a, '_> {
    /// D-NO-RESULT at `e`, a value of no result (`()`) where a value
    /// stands, when it is a call or an `await`, worded with its text, as
    /// the walk reported it (rulings ▸ Forty-sixth round 9; moved here,
    /// question 428 (c)).
    /// Any other such value under a want is a fault reported elsewhere;
    /// with no want, None: it is no value asked for.
    #[inline(never)]
    pub(super) fn no_result(
        &mut self,
        e: &ldh_ir::ast::Expr,
        want: &super::Want,
    ) -> Option<super::Reported> {
        use ldh_ir::ast::ExprKind as K;
        if matches!(e.kind, K::Call(_) | K::ChainCall(_) | K::Await(_)) {
            let text = self.text(e.origin);
            let d = self.catalog(ldh_diag::Code::NoResult, e.origin, &[("call", text)]);
            self.report_moved(vec![d]);
            return Some(super::Reported::issued());
        }
        match want {
            super::Want::Nothing => None,
            _ => Some(self.elsewhere(e.origin, "a value with no result")),
        }
    }

    /// D-TYPE-AS-VALUE for `sprite.m`, a part's enum named alone where a
    /// value or a place stands (`lead.Hat`), spanning from `at`'s start to
    /// `m`'s end, as the walk spanned it (parts.rs ▸ part_enum_as_value).
    /// None where `m` names no part's enum.
    #[inline(never)]
    pub(super) fn part_enum_as_value(
        &mut self,
        at: Origin,
        sprite: &str,
        m: super::super::tree::Ident<'a>,
    ) -> Option<super::Reported> {
        let span = self.span(
            at.file.0,
            ldh_ir::ast::Span {
                start: at.span.start,
                end: m.span.end,
            },
        );
        let d = crate::parts::part_enum_as_value(self.decls.syms, sprite, m.text, span)?;
        self.report_moved(vec![d]);
        Some(super::Reported::issued())
    }
}
