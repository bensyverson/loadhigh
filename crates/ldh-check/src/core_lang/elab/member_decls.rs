//! `base.f` where `base` names a declaration, a built-in or a std
//! module's declaration rather than a value (members.rs ▸ field_read).

use super::super::resolve::Res;
use super::super::tree::{Expr, ExprKind, Ident};
use super::members::ident_origin;
use super::{Elab, Val};
use crate::builtins;
use crate::symbols::Def;
use ldh_ir::ast::Origin;

impl<'a> Elab<'a, '_> {
    /// `base.f` where `base` names a declaration, a built-in or a std
    /// module's declaration rather than a value; None otherwise. Out of
    /// line: `field_read` is on the nested-expression recursion, and this
    /// one's temporaries would grow its frame (project/gotchas.md).
    #[inline(never)]
    pub(super) fn declared_member(
        &mut self,
        origin: Origin,
        base: &Expr<'a>,
        f: Ident<'a>,
    ) -> Option<Val> {
        if let ExprKind::Name(n) = &base.kind
            && let Some(&res) = self.names.by_origin.get(&base.origin)
        {
            match res {
                Res::Item(Def::Module) => {
                    self.resolved(base.origin, res);
                    return Some(self.std_value(origin, base, f));
                }
                // A declared pool is a value (names.rs), read as one.
                Res::Item(def) if !matches!(def, Def::Var | Def::Const | Def::Pool) => {
                    self.resolved(base.origin, res);
                    let (n, def) = self.imported_member(n).unwrap_or((*n, def));
                    return Some(self.decl_member(origin, base.origin, n, def, f));
                }
                Res::Builtin if builtins::INPUTS.contains(n) => {
                    self.resolved(base.origin, res);
                    return Some(self.button(origin, base.origin, n, f));
                }
                // A member of a built-in that is no value alone (rulings ▸
                // Sixty-second round 5).
                Res::Builtin if matches!(*n, "oam" | "bg") => {
                    self.resolved(base.origin, res);
                    self.record(base.origin, &super::Work::Unknown);
                    let at = ident_origin(origin, f.span);
                    if *n == "oam" {
                        return Some(self.oam_member(origin, at, f.text));
                    }
                    return Some(self.bg_member(origin, at, f.text));
                }
                _ => {}
            }
        }
        // `m.E.member`: a member of a std module's declaration.
        if let ExprKind::Field(inner, d) = &base.kind
            && let Some((q, def)) = self.std_member_of(inner, d.text)
            && !matches!(def, Def::Var | Def::Const)
        {
            self.resolved(inner.origin, Res::Item(Def::Module));
            return Some(self.decl_member(origin, base.origin, q, def, f));
        }
        // `lead.Hat.narrow`: a variant of a part's enum.
        if let ExprKind::Field(inner, d) = &base.kind {
            return self.part_variant(origin, inner, d.text, f);
        }
        None
    }
}
