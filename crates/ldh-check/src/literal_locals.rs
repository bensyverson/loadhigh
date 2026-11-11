//! A local from a bare literal (03 ▸ Inference): a `let` or `var` with no
//! written type whose initializer is literal-only takes the smallest type
//! holding every literal it is given (rulings ▸ Forty-sixth round 5,
//! question 200): `u8` for `0`, `i8` for `-1`, `u16` for `300`, `fx` or
//! `px` for a fixed-point literal, so `var x = 0; x = 300` makes `x: u16`,
//! and a compound assignment never changes it (`x -= 1` keeps `u8`). `rand`
//! on two bare literals with no expected type is typed the same way
//! (rulings ▸ Thirty-third round 2). A use as a value never promotes it:
//! the local is its type at every use (question 201), and a fixed-point
//! value given to an integer local is the mismatch it is anywhere
//! (question 202).
//!
//! The literals are read by the single forward scan rule 3 of 03 ▸
//! Inference allows, done once per item before its walk (literal_scan.rs),
//! which credits each write to the local it writes, not to its name. An
//! assignment of a typed value promotes the local as a literal does
//! (question 201), but its type is known only to the walk, so such a local
//! is untyped until the walk reaches its first typed assignment, and from
//! there is the smallest type holding that value and its literals
//! ([`Checker::promote_by_assignment`]; question 211). A local passed as
//! `&x` stays untyped (question 210).

use ldh_syntax::ast::{Expr, Name, NameRef, Place};

use crate::check::{Checker, Local, LocalKind};
use crate::literal_scan::{Lit, Written, literal, rand_bounds, scan};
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
    /// Scans `item`'s literal writes before its walk. Out of line: `item`'s
    /// frame sits under the whole walk (project/gotchas.md).
    #[inline(never)]
    pub(crate) fn scan_literal_writes(&mut self, item: &ldh_syntax::ast::Item<'a>) {
        let rand_builtin = self.syms.def("rand").is_none();
        self.literal_writes = Some(Box::new(scan(
            item.syntax(),
            item.source_text(),
            rand_builtin,
        )));
    }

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
        if declared.is_none() {
            self.destructured_tuple(p, value);
        }
        let (ty, literal) = match declared {
            Some(t) => (t, None),
            None => self.untyped_local(binder, v, value),
        };
        self.bind_pattern(p, &ty, PatternAt::Binding, LocalKind::Let, "let");
        if let (Some(t), Some(b)) = (literal, binder) {
            self.set_literal(b.text, t);
        }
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
        let (ty, literal) = match declared {
            Some(t) => (t, None),
            None => self.untyped_local(Some(name), v, value),
        };
        let decl = format!("var {}", name.text);
        let local = Local {
            ty,
            kind: LocalKind::Var,
            literal,
        };
        self.bind(name, &decl, local);
    }

    /// A local with no written type: its type, and its literal type when
    /// its initializer is literal-only and 03 ▸ Inference types it. A local
    /// a typed value is assigned to is untyped until the walk reaches that
    /// assignment ([`Self::promote_by_assignment`]).
    fn untyped_local(
        &self,
        name: Option<Name<'a>>,
        v: Ty,
        value: Option<Expr<'a>>,
    ) -> (Ty, Option<Ty>) {
        match self.literal_type(name, &v, value) {
            Some(Some((t, true))) => (Ty::Unknown, Some(t)),
            Some(Some((t, false))) => (t.clone(), Some(t)),
            Some(None) => (Ty::Unknown, None),
            None => (v, None),
        }
    }

    /// The literal type of the local declared by `name` whose initializer
    /// `value` types as `v`, from the item's literal writes to that local
    /// (literal_scan.rs), and whether a typed value is assigned to it too:
    /// None when the initializer is not literal-only, Some(None) where the
    /// type is not known.
    fn literal_type(
        &self,
        name: Option<Name<'a>>,
        v: &Ty,
        value: Option<Expr<'a>>,
    ) -> Option<Option<(Ty, bool)>> {
        let rand_builtin = self.syms.def("rand").is_none();
        let init = match (v, value) {
            (Ty::IntLit(x), _) => Lit::Int(*x, *x),
            (Ty::FixedLit, Some(e)) => match literal(e, false) {
                Some(l @ Lit::Fixed(..)) => l,
                _ => return Some(None),
            },
            (Ty::FixedLit, None) => return Some(None),
            (Ty::Unknown, Some(e)) if rand_builtin => Lit::Int(
                rand_bounds(e).map(|(a, b)| a.min(b))?,
                rand_bounds(e).map(|(a, b)| a.max(b))?,
            ),
            _ => return None,
        };
        let (Some(name), Some(writes)) = (name, self.literal_writes.as_deref()) else {
            return Some(None);
        };
        let w = writes.of(name.token.start);
        if w.by_ref {
            return Some(None);
        }
        Some(promoted(init, w).map(|t| (t, w.other)))
    }

    /// `x = v` where `x` is a literal-only local and `v` a typed number of
    /// its kind: the local becomes the smallest type holding both, from
    /// here on, and `target`, the place's type, with it (question 201).
    /// Out of line, so the statement walk's frame stays small.
    #[inline(never)]
    pub(crate) fn promote_by_assignment(&mut self, place: Place<'a>, v: &Ty, target: &mut Ty) {
        if !place.segments().is_empty() {
            return;
        }
        let Some(name) = place.base() else { return };
        let Some(local) = self.local(name.text) else {
            return;
        };
        let Some(lit) = local.literal.clone() else {
            return;
        };
        let current = if local.ty.is_known() {
            local.ty.clone()
        } else {
            lit
        };
        let joined = match (&current, v.numeric()) {
            (Ty::Int(a), Ty::Int(b)) => int_holding(a.min().min(b.min()), a.max().max(b.max())),
            (Ty::Fx, Ty::Fx) => Some(Ty::Fx),
            (Ty::Fx | Ty::Px, Ty::Px) | (Ty::Px, Ty::Fx) => Some(Ty::Px),
            _ => None,
        };
        if let Some(t) = joined {
            self.set_local_ty(name.text, t.clone());
            *target = t;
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

/// The literal type of a local initialized with `init` and given `w`, or
/// None where 03 does not state it.
fn promoted(init: Lit, w: Written) -> Option<Ty> {
    match init {
        // A fixed-point literal given to an integer local does not promote
        // it (question 202): the walk finds that assignment a mismatch.
        Lit::Int(lo, hi) => {
            let (min, max) = w.int.map_or((lo, hi), |(a, b)| (a.min(lo), b.max(hi)));
            int_holding(min, max)
        }
        Lit::Fixed(lo, hi) => {
            let fx = |v: i64| holds_fixed(&Ty::Fx, v) == Some(true);
            if !fx(lo) || !fx(hi) {
                return None;
            }
            let ints = w
                .int
                .map(|(a, b)| (a.saturating_mul(256), b.saturating_mul(256)));
            let (min, max) = [ints, w.fixed]
                .into_iter()
                .flatten()
                .fold((lo, hi), |(a, b), (c, d)| (a.min(c), b.max(d)));
            [Ty::Fx, Ty::Px]
                .into_iter()
                .find(|t| holds_fixed(t, min) == Some(true) && holds_fixed(t, max) == Some(true))
        }
    }
}
