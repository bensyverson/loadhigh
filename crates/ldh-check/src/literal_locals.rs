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
//!
//! A step, `k = k + 1` (a value of the local itself and literals alone),
//! is typed at the declaration with the local read as its literal type:
//! where every step gives that same type back, the steps keep it and the
//! local is that type at every use, as if only literals were assigned
//! ([`Checker::steps_keep`]). A step that gives another type (`k = k - 1`
//! on a `u8` is an `i16`, 04 §6) leaves the local untyped, as any other
//! typed assignment does before the walk reaches it (question 230).

use ldh_syntax::ast::{Expr, Name, NameRef, Place};

use crate::check::{Checker, Local, LocalKind};
use crate::literal_scan::{Lit, Written, literal, rand_bounds, scan};
use crate::patterns::PatternAt;
use crate::ty::{IntTy, Ty};
use crate::write::holds_fixed;

/// What a literal-only local may still be promoted from: its type so far
/// and, for an integer local, the range of the values it is given so far,
/// its literals' first, which a typed assignment joins (03 ▸ Inference: the
/// smallest type holding the value and the literals).
#[derive(Debug, Clone)]
pub(crate) struct Promotable {
    pub ty: Ty,
    pub range: Option<(i64, i64)>,
}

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
            literal: literal.map(Box::new),
        };
        self.bind(name, &decl, local);
    }

    /// A local with no written type: its type, and its literal type when
    /// its initializer is literal-only and 03 ▸ Inference types it. A local
    /// a typed value is assigned to, other than steps that keep its type,
    /// is untyped until the walk reaches that assignment
    /// ([`Self::promote_by_assignment`]).
    fn untyped_local(
        &mut self,
        name: Option<Name<'a>>,
        v: Ty,
        value: Option<Expr<'a>>,
    ) -> (Ty, Option<Promotable>) {
        match self.literal_type(name, &v, value) {
            Some(Some((p, w))) if !w.other => (p.ty.clone(), Some(p)),
            Some(Some((p, w))) if !w.foreign && self.steps_keep(name, &p.ty) => {
                (p.ty.clone(), Some(p))
            }
            Some(Some((p, _))) => (Ty::Unknown, Some(p)),
            Some(None) => (Ty::Unknown, None),
            None => (v, None),
        }
    }

    /// Whether every step written to the local `name` declares
    /// (literal_scan.rs) types as `ty` with the local read as `ty`. Each
    /// value is typed here, at the declaration, in a scope of its own, and
    /// what typing it reports is dropped: the walk types it again where it
    /// stands. A step reads only the local and literals, so typing it early
    /// sees nothing the walk would not.
    fn steps_keep(&mut self, name: Option<Name<'a>>, ty: &Ty) -> bool {
        let Some(name) = name else { return false };
        let steps = match self.literal_writes.as_deref() {
            Some(w) => w.steps(name.token.start).to_vec(),
            None => return false,
        };
        if steps.is_empty() {
            return false;
        }
        let reported = self.out.diags.len();
        self.push();
        let local = Local {
            ty: ty.clone(),
            kind: LocalKind::Var,
            literal: None,
        };
        self.bind(name, "var", local);
        let keeps = steps.into_iter().all(|e| self.expr_expecting(e, ty) == *ty);
        self.pop();
        self.out.diags.truncate(reported);
        keeps
    }

    /// The literal type of the local declared by `name` whose initializer
    /// `value` types as `v`, from the item's literal writes to that local
    /// (literal_scan.rs), and what else the item writes to it: None when
    /// the initializer is not literal-only, Some(None) where the type is not
    /// known.
    fn literal_type(
        &self,
        name: Option<Name<'a>>,
        v: &Ty,
        value: Option<Expr<'a>>,
    ) -> Option<Option<(Promotable, Written)>> {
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
        Some(promoted(init, w).map(|p| (p, w)))
    }

    /// `x = v` where `x` is a literal-only local and `v` a typed number of
    /// its kind: the local becomes the smallest type holding `v` and every
    /// value it was given before, its literals' range and not its type's
    /// (review rv20 F1), from here on, and `target`, the place's type, with
    /// it (question 201). Out of line, so the statement walk's frame stays
    /// small.
    #[inline(never)]
    pub(crate) fn promote_by_assignment(&mut self, place: Place<'a>, v: &Ty, target: &mut Ty) {
        if !place.segments().is_empty() {
            return;
        }
        let Some(name) = place.base() else { return };
        let Some(local) = self.local(name.text) else {
            return;
        };
        let Some(lit) = local.literal.as_deref() else {
            return;
        };
        let current = if local.ty.is_known() {
            &local.ty
        } else {
            &lit.ty
        };
        let joined = match (current, v.numeric()) {
            (Ty::Int(_), Ty::Int(b)) => {
                let (lo, hi) = lit.range.map_or((b.min(), b.max()), |(lo, hi)| {
                    (lo.min(b.min()), hi.max(b.max()))
                });
                int_holding(lo, hi).map(|ty| Promotable {
                    ty,
                    range: Some((lo, hi)),
                })
            }
            (Ty::Fx, Ty::Fx) => Some(fixed(Ty::Fx)),
            (Ty::Fx | Ty::Px, Ty::Px) | (Ty::Px, Ty::Fx) => Some(fixed(Ty::Px)),
            _ => None,
        };
        if let Some(p) = joined {
            *target = p.ty.clone();
            self.set_local_ty(name.text, p);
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

/// A fixed-point local's promotable type, which has no range to join.
fn fixed(ty: Ty) -> Promotable {
    Promotable { ty, range: None }
}

/// The literal type of a local initialized with `init` and given `w`, with
/// its literals' range, or None where 03 does not state it.
fn promoted(init: Lit, w: Written) -> Option<Promotable> {
    match init {
        // A fixed-point literal given to an integer local does not promote
        // it (question 202): the walk finds that assignment a mismatch.
        Lit::Int(lo, hi) => {
            let (min, max) = w.int.map_or((lo, hi), |(a, b)| (a.min(lo), b.max(hi)));
            int_holding(min, max).map(|ty| Promotable {
                ty,
                range: Some((min, max)),
            })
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
                .map(fixed)
        }
    }
}
