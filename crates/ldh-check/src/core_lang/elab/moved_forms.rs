//! Checks of a statement form's typed parts, moved here from the walk
//! over the CST (design part 12 ▸ Where the checks no judge owns live,
//! Revision 901; question 428 (c)), each with the walk's wording and span
//! and reported as a moved check is (moved_checks.rs ▸ report_moved).

use ldh_diag::Code;
use ldh_ir::ast::{Expr as Typed, ExprKind as TKind, Origin};

use crate::core_lang::resolve::Res;
use crate::core_lang::tree::ExprKind as CKind;
use crate::symbols::Def;

use super::Elab;

impl<'a> Elab<'a, '_> {
    /// D-TARGETS-SHAPE for each field `menu targets` reads that the
    /// records of `list` lack (wait_forms.rs ▸ missing_target_fields).
    #[inline(never)]
    pub(super) fn targets_shape(&mut self, list: &Typed) {
        let ty = self.decls.old(&list.ty);
        let Some((record, missing)) =
            crate::wait_forms::missing_target_fields(&ty, self.decls.syms)
        else {
            return;
        };
        let text = self.text(list.origin);
        let diags = missing
            .iter()
            .map(|(field, ty)| {
                self.catalog(
                    Code::TargetsShape,
                    list.origin,
                    &[
                        ("list", text),
                        ("record", record),
                        ("field", field),
                        ("ty", ty),
                    ],
                )
            })
            .collect();
        self.report_moved(diags);
    }

    /// D-TYPE-MISMATCH at `at`, the name `name`, which names something of
    /// another kind (`got`: a value's type, else what `name` declares:
    /// asset_names.rs ▸ declared_kind) where `place` (`play`, `music`, `on
    /// hit`) expects `want`. None where what it names is not known.
    #[inline(never)]
    pub(super) fn wrong_kind_rule(
        &mut self,
        (at, name): (Origin, &str),
        got: Option<&ldh_ir::ast::Type>,
        (want, place, remedy): (&str, &str, &str),
    ) -> Option<super::Reported> {
        let got = match got {
            Some(t) => Some(self.decls.old(t))
                .filter(crate::ty::Ty::is_known)
                .map(|t| t.to_string()),
            None => crate::asset_names::declared_kind(self.decls.syms, name),
        }?;
        let d = self
            .catalog(
                Code::TypeMismatch,
                at,
                &[
                    ("want", want),
                    ("place", place),
                    ("got", &got),
                    ("expr", name),
                ],
            )
            .with_remedy(remedy);
        self.report_moved(vec![d]);
        Some(super::Reported::issued())
    }

    /// W-UNREACHABLE at the `else` of the spawn statement or `let … =
    /// spawn … else` at `at` when its spawn is into a declared `recycle`
    /// pool, which no parameter's name hides (recycle.rs).
    #[inline(never)]
    pub(super) fn recycling_else_rule(&mut self, at: Origin) {
        use ldh_syntax::ast::{Expr as SExpr, Stmt as SStmt};
        let node = self
            .cst_node(at)
            .or_else(|| self.cst_node_spanning(at, ldh_syntax::NodeKind::LetStmt));
        let Some(node) = node else {
            return;
        };
        let (spawn, otherwise) = match SStmt::cast(node) {
            Some(SStmt::Spawn(s)) => (s.0, s.else_block()),
            Some(SStmt::Let(l)) => match l.value() {
                Some(SExpr::Spawn(s)) => (s.0, l.else_block()),
                _ => return,
            },
            _ => return,
        };
        let (Some(otherwise), Some(pool)) = (otherwise, crate::recycle::spawn_pool(spawn)) else {
            return;
        };
        let syms = self.decls.syms;
        let recycles = syms.def(pool.text) == Some(Def::Pool)
            && syms.pools.get(pool.text).is_some_and(|p| p.recycle)
            && self.pool_param(pool.text).is_none();
        if !recycles {
            return;
        }
        let parse = &self.files[at.file.0 as usize];
        let d = crate::recycle::recycling_else(parse, spawn, otherwise, pool.text);
        self.report_moved(vec![d]);
    }

    /// D-WAIT-ZERO over the `wait` statement at `at` whose count `e`
    /// (typed `count` where it fits a count) is a constant 0: a literal, a
    /// top-level `let` folded to 0 or a fold of literals, whatever the
    /// count's type (wait_counts.rs). The remedy names a count written
    /// otherwise than `0`.
    #[inline(never)]
    pub(super) fn wait_zero_rule(
        &mut self,
        at: Origin,
        e: &crate::core_lang::tree::Expr<'a>,
        count: Option<&Typed>,
    ) {
        let constant = match &e.kind {
            CKind::Name(n) => {
                self.names.by_origin.get(&e.origin) == Some(&Res::Item(Def::Const))
                    && self.decls.zeros.contains(n)
            }
            _ => false,
        };
        let literal = count.is_some_and(|c| matches!(&c.kind, TKind::Const(v) if v.raw() == 0));
        if !constant && !literal {
            return;
        }
        let written = self.text(at).strip_prefix("wait").unwrap_or("").trim();
        let d = self.catalog(Code::WaitZero, at, &[]);
        let d = if written == "0" {
            d
        } else {
            d.with_remedy(format!("delete it, or yield: {written} is 0"))
        };
        self.report_moved(vec![d]);
    }
}
