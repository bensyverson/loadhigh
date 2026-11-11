//! D-NESTING-TOO-DEEP at the checker's own depth limit (expr.rs ▸
//! MAX_EXPR_DEPTH; rulings ▸ Forty-ninth round 16, question 292, leaf
//! `1RMWGH`): an expression nested deeper is not typed and its names are
//! not resolved, so it is reported rather than passed unchecked. Once per
//! item, as ldh-syntax reports its own limits (02 ▸ Nesting limits).

use ldh_diag::Code;
use ldh_syntax::ast::Expr;

use crate::check::Checker;
use crate::expr::MAX_EXPR_DEPTH;

impl<'a> Checker<'a, '_> {
    /// Reports `e`, which stands past the depth limit, unless its item has
    /// been. Reads `e`'s first token only: past the limit a recovered tree
    /// can be thousands of nodes deep, which a recursive read would not
    /// survive (effects/walk.rs ▸ start).
    #[inline(never)]
    pub(crate) fn too_deep(&mut self, e: Expr<'a>) {
        let label = (!self.label.is_empty()).then_some(self.label.as_str());
        // This item's diagnostics are the last pushed.
        let reported = self
            .out
            .diags
            .iter()
            .rev()
            .take_while(|d| d.item.as_deref() == label)
            .any(|d| d.code == Code::NestingTooDeep);
        if reported {
            return;
        }
        let n = e.syntax();
        let Some(start) = crate::effects::walk::start(n) else {
            return;
        };
        let rest = &n.source[start..];
        let ident = rest
            .find(|c: char| !(c.is_alphanumeric() || c == '_'))
            .unwrap_or(rest.len());
        let len = if ident > 0 {
            ident
        } else {
            rest.chars().next().map_or(0, char::len_utf8)
        };
        let found = &rest[..len];
        let limit = MAX_EXPR_DEPTH.to_string();
        self.report(
            Code::NestingTooDeep,
            start,
            start + len,
            &[("found", found), ("limit", &limit)],
        );
    }
}
