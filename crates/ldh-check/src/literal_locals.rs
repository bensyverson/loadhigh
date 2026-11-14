//! A local from a bare literal (03 ▸ Inference; rulings ▸ Eighty-first
//! round 2): a `let` or `var` with no written type whose initializer is
//! literal-only takes its literal's own type at its declaration, the
//! smallest type holding it: `u8` for `0`, `i8` for `-1`, `u16` for `300`,
//! `fx` or `px` for a fixed-point literal. `rand` on two bare literals
//! with no expected type is typed the same way (rulings ▸ Thirty-third
//! round 2). No later line widens it: a write is held to that type as one
//! to a typed local is, and the elaborator reports what does not fit
//! (D-LITERAL-RANGE, D-NARROWING; core_lang/elab/infer_locals.rs).

use ldh_syntax::ast::{Expr, Name, NameRef};

use crate::check::{Checker, Local, LocalKind};
use crate::literal_scan::{Lit, literal, rand_bounds};
use crate::patterns::PatternAt;
use crate::ty::{IntTy, Ty};
use crate::write::holds_fixed;

/// The smallest integer type holding `min..=max`, unsigned when `min` is
/// not negative, `u8` or `i8` first (04 §6: a literal operand takes the
/// smallest type holding both sides).
pub(crate) fn int_holding(min: i64, max: i64) -> Option<Ty> {
    let widths = if min >= 0 {
        [IntTy::U8, IntTy::U16, IntTy::U32]
    } else {
        [IntTy::I8, IntTy::I16, IntTy::I32]
    };
    widths
        .into_iter()
        .find(|t| t.holds(min) && t.holds(max))
        .map(Ty::Int)
}

impl<'a> Checker<'a, '_> {
    /// Binds `let p = value`, typed `declared` when written, else from the
    /// initializer's type `v`. Out of line, so the statement walk's frame
    /// stays small (tests/depth.rs).
    #[inline(never)]
    pub(crate) fn bind_let(
        &mut self,
        p: ldh_syntax::ast::Pattern<'a>,
        binder: Option<Name<'a>>,
        declared: Option<Ty>,
        v: Ty,
        value: Option<Expr<'a>>,
    ) {
        if declared.is_none() && self.destructured_locals(p, value) {
            return;
        }
        let v = self.stored_untyped(v, value, binder.map(|b| b.text), declared.is_some());
        let ty = match declared {
            Some(t) => t,
            None => self.untyped_local(v, value),
        };
        self.bind_pattern(p, &ty, PatternAt::Binding, LocalKind::Let, "let");
    }

    /// Binds `var name = value`, as [`Self::bind_let`] does.
    #[inline(never)]
    pub(crate) fn bind_var(
        &mut self,
        name: Name<'a>,
        declared: Option<Ty>,
        v: Ty,
        value: Option<Expr<'a>>,
    ) {
        let v = self.stored_untyped(v, value, Some(name.text), declared.is_some());
        let ty = match declared {
            Some(t) => t,
            None => self.untyped_local(v, value),
        };
        let decl = format!("var {}", name.text);
        let local = Local {
            ty,
            kind: LocalKind::Var,
        };
        self.bind(name, &decl, local);
    }

    /// The type of a local with no written type whose initializer `value`
    /// types as `v`: its literal's own type where the initializer is
    /// literal-only, else `v`. A literal no type holds is Unknown, and the
    /// elaborator reports it.
    pub(crate) fn untyped_local(&self, v: Ty, value: Option<Expr<'a>>) -> Ty {
        let rand_builtin = self.syms.def("rand").is_none();
        match (&v, value) {
            (Ty::IntLit(x), _) => int_holding(*x, *x).unwrap_or(Ty::Unknown),
            (Ty::FixedLit, Some(e)) => match literal(e, false) {
                Some(Lit::Fixed(lo, hi)) => [Ty::Fx, Ty::Px]
                    .into_iter()
                    .find(|t| holds_fixed(t, lo) == Some(true) && holds_fixed(t, hi) == Some(true))
                    .unwrap_or(Ty::Unknown),
                _ => Ty::Unknown,
            },
            (Ty::FixedLit, None) => Ty::Unknown,
            (Ty::Unknown, Some(e)) if rand_builtin => match rand_bounds(e) {
                Some((a, b)) => int_holding(a.min(b), a.max(b)).unwrap_or(Ty::Unknown),
                None => v,
            },
            _ => v,
        }
    }

    /// Types bare name `n` where its context expects `want`: a member of
    /// the expected type written without its dot (implicit.rs ▸
    /// bare_member); None to type it as usual. Out of line: this runs once
    /// per nested call (tests/depth.rs).
    #[inline(never)]
    pub(crate) fn name_expecting(&mut self, n: NameRef<'a>, want: &Ty) -> Option<Ty> {
        self.bare_name_expecting(n.name()?, want)
    }
}
