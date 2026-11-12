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
//! ([`Checker::promote_by_assignment`]); a use before a write that widens
//! it is D-ANNOTATION-NEEDED (question 211), and `&x` against an `inout`
//! promotes it as an assignment does (question 210; literal_widen.rs).
//!
//! A step, `k = k + 1` (a value of the local itself and literals alone),
//! is typed at the declaration: an integer local takes the smallest
//! consistent type, the first of `u8`, `i8`, `u16`, `i16`, `u32`, `i32`
//! holding its literals into which every step fits with the local read as
//! that type (rulings ▸ Forty-seventh round 4, question 230), so `k = k -
//! 1` from 0 is an `i8`; where none is, D-ANNOTATION-NEEDED. The local is
//! that type at every use ([`Checker::steps_type`]). A step that gives no
//! integer, and a local with steps and another typed write, leave it
//! untyped, as any typed assignment does before the walk reaches it.

use ldh_diag::Code;
use ldh_syntax::ast::{Expr, Name, NameRef, Place};

use crate::check::{Checker, Local, LocalKind};
use crate::literal_scan::{Lit, Written, literal, rand_bounds, scan};
use crate::literal_widen::{DeclSite, Widening};
use crate::patterns::PatternAt;
use crate::ty::{IntTy, Ty};
use crate::write::holds_fixed;

/// The types a literal-only integer local with steps is tried as, in order
/// (rulings ▸ Forty-seventh round 4, question 230).
const STEP_TRIES: [IntTy; 6] = [
    IntTy::U8,
    IntTy::I8,
    IntTy::U16,
    IntTy::I16,
    IntTy::U32,
    IntTy::I32,
];

/// What the steps written to a literal-only local make of it.
enum Steps<'a> {
    /// The first type every step fits, and the first step its literals'
    /// own type does not (W-WIDENED-LOCAL's cause).
    Typed(Ty, Option<Expr<'a>>),
    /// Each try gave an integer too wide for it: D-ANNOTATION-NEEDED, whose
    /// example writes the widest type tried. The checker's arithmetic
    /// gives at most an `i32`, so only literals no `i32` holds (`var k =
    /// 4000000000`, a `u32`) come here.
    Inconsistent(Ty),
    /// The first type every step fits, but only because a step's row stops
    /// at 32 bits (rulings ▸ Forty-eighth round 24): D-ANNOTATION-NEEDED
    /// (literal_widen.rs).
    Capped(Ty),
    /// Not typed by its steps: untyped until the walk reaches a typed
    /// assignment, as before the ruling.
    Untyped,
}

/// What a literal-only local may still be promoted from: its type so far
/// and, for an integer local, the range of the values it is given so far,
/// its literals' first, which a typed assignment joins (03 ▸ Inference: the
/// smallest type holding the value and the literals).
#[derive(Debug, Clone)]
pub(crate) struct Promotable {
    pub ty: Ty,
    pub range: Option<(i64, i64)>,
    /// Where the local is declared, for D-ANNOTATION-NEEDED at a use before
    /// a write that widens it (literal_widen.rs); None for a binder, and
    /// once that is reported.
    pub decl: Option<std::rc::Rc<DeclSite>>,
    /// Read since its type was last set.
    pub read: bool,
}

impl Promotable {
    pub(crate) fn new(ty: Ty, range: Option<(i64, i64)>) -> Promotable {
        Promotable {
            ty,
            range,
            decl: None,
            read: false,
        }
    }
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
        if declared.is_none() && self.destructured_locals(p, value) {
            return;
        }
        let v = self.stored_untyped(v, value, binder.map(|b| b.text), declared.is_some());
        let (ty, literal) = match declared {
            Some(t) => (t, None),
            None => self.untyped_local("let", binder, v, value),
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
        let v = self.stored_untyped(v, value, Some(name.text), declared.is_some());
        let (ty, literal) = match declared {
            Some(t) => (t, None),
            None => self.untyped_local("var", Some(name), v, value),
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
    pub(crate) fn untyped_local(
        &mut self,
        keyword: &str,
        name: Option<Name<'a>>,
        v: Ty,
        value: Option<Expr<'a>>,
    ) -> (Ty, Option<Promotable>) {
        // The literals' own type, and the step that widened it.
        let mut stepped = None;
        let (ty, literal) = match self.literal_type(name, &v, value) {
            Some(Some((p, w))) if !w.other => (p.ty.clone(), Some(p)),
            Some(Some((mut p, w))) if !w.foreign => match self.steps_type(name, &p) {
                Steps::Typed(ty, cause) => {
                    stepped = cause.map(|c| (p.ty.clone(), c));
                    p.ty = ty.clone();
                    (ty, Some(p))
                }
                Steps::Inconsistent(widest) => {
                    self.steps_need_annotation(keyword, name, value, &widest);
                    (Ty::Unknown, None)
                }
                Steps::Capped(ty) => {
                    self.capped_need_annotation(keyword, name, value, &p.ty, &ty);
                    (Ty::Unknown, None)
                }
                Steps::Untyped => (Ty::Unknown, Some(p)),
            },
            Some(Some((p, _))) => (Ty::Unknown, Some(p)),
            Some(None) => (Ty::Unknown, None),
            None => (v, None),
        };
        let literal = match (literal, name, value) {
            (Some(mut p), Some(n), Some(e)) => {
                let own = stepped.as_ref().map_or(&p.ty, |(own, _)| own).clone();
                let site = DeclSite::new(keyword, n, e, own);
                if let Some((_, step)) = stepped {
                    let cause = format!("{} = {}", n.text, step.syntax().text().trim());
                    self.widened_local(&site, &p.ty, &cause, step.syntax().range().0);
                }
                p.decl = Some(site);
                Some(p)
            }
            (p, ..) => p,
        };
        (ty, literal)
    }

    /// The type the steps written to the local `name` declares
    /// (literal_scan.rs) give it (rulings ▸ Forty-seventh round 4, question
    /// 230): for an integer local, the first of `u8`, `i8`, `u16`, `i16`,
    /// `u32`, `i32` that holds its literals' range `p.range` and holds what
    /// every step gives with the local read as that type; for a fixed-point
    /// one, its literal type, where every step gives it back. Each value is
    /// typed here, at the declaration, in a scope of its own, at most six
    /// times, and what typing it reports is dropped: the walk types it again
    /// where it stands. A step reads only the local and literals, so typing
    /// it early sees nothing the walk would not.
    fn steps_type(&mut self, name: Option<Name<'a>>, p: &Promotable) -> Steps<'a> {
        let Some(name) = name else {
            return Steps::Untyped;
        };
        let steps = match self.literal_writes.as_deref() {
            Some(w) => w.steps(name.token.start).to_vec(),
            None => return Steps::Untyped,
        };
        if steps.is_empty() {
            return Steps::Untyped;
        }
        let tries: Vec<Ty> = match (&p.ty, p.range) {
            (Ty::Int(_), Some((lo, hi))) => STEP_TRIES
                .into_iter()
                .filter(|t| t.holds(lo) && t.holds(hi))
                .map(Ty::Int)
                .collect(),
            (ty, _) => vec![ty.clone()],
        };
        let Some(widest) = tries.last().cloned() else {
            return Steps::Untyped;
        };
        let reported = self.out.diags.len();
        // Whether every try failed only on an integer too wide for it.
        let mut only_wider = true;
        let mut found = None;
        // The first try is the literals' own type: the step it fails on.
        let mut cause = None;
        for ty in tries {
            self.push();
            let local = Local {
                ty: ty.clone(),
                kind: LocalKind::Var,
                literal: None,
            };
            self.bind(name, "var", local);
            let mut fits = true;
            for e in &steps {
                let got = self.expr_expecting(*e, &ty);
                match (&ty, got.numeric()) {
                    (Ty::Int(t), Ty::Int(g)) if t.holds(g.min()) && t.holds(g.max()) => {}
                    (Ty::Int(_), Ty::Int(_)) => fits = false,
                    _ if got == ty => {}
                    _ => {
                        fits = false;
                        only_wider = false;
                    }
                }
                if !fits {
                    cause = cause.or(Some(*e));
                    break;
                }
            }
            self.pop();
            if fits {
                found = Some(ty);
                break;
            }
        }
        self.out.diags.truncate(reported);
        match found {
            // The last try typed is the one found, so the recorded types
            // are its.
            Some(ty) if self.steps_capped(&steps) => Steps::Capped(ty),
            Some(ty) => Steps::Typed(ty, cause),
            None if only_wider => Steps::Inconsistent(widest),
            None => Steps::Untyped,
        }
    }

    /// D-ANNOTATION-NEEDED at the local `name` declares, which no type of
    /// [`STEP_TRIES`] holds with its steps (question 230).
    #[inline(never)]
    fn steps_need_annotation(
        &mut self,
        keyword: &str,
        name: Option<Name<'a>>,
        value: Option<Expr<'a>>,
        widest: &Ty,
    ) {
        let (Some(name), Some(value)) = (name, value) else {
            return;
        };
        let why = format!(
            "no integer type holds every value assigned to {}",
            name.text
        );
        // The annotation alone leaves the step too wide for the type (review
        // rv23 F5): the example casts the first step back to it.
        let step = self
            .literal_writes
            .as_deref()
            .and_then(|w| w.steps(name.token.start).first().copied())
            .map(|e| {
                format!(
                    ", and cast each step: {} = ({}) as {widest}",
                    name.text,
                    e.syntax().text().trim()
                )
            })
            .unwrap_or_default();
        let example = format!(
            "{keyword} {}: {widest} = {}{step}",
            name.text,
            value.syntax().text().trim()
        );
        let start = name.token.start;
        self.report(
            Code::AnnotationNeeded,
            start,
            start + name.text.len(),
            &[("name", name.text), ("why", &why), ("example", &example)],
        );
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
        Some(promoted(init, w).map(|p| (p, w)))
    }

    /// `x = v` where `x` is a literal-only local and `v` a typed number of
    /// its kind: the local becomes the smallest type holding `v` and every
    /// value it was given before, its literals' range and not its type's
    /// (review rv20 F1), from here on, and `target`, the place's type, with
    /// it (question 201); `&x` against an `inout` comes here too (question
    /// 210). Where the local was read since its type was last set and
    /// `write` widens it, D-ANNOTATION-NEEDED at its declaration, once
    /// (question 211; literal_widen.rs). Out of line, so the statement
    /// walk's frame stays small.
    #[inline(never)]
    pub(crate) fn promote_by_assignment(
        &mut self,
        place: Place<'a>,
        v: &Ty,
        target: &mut Ty,
        write: Widening<'_>,
    ) {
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
                int_holding(lo, hi).map(|ty| Promotable::new(ty, Some((lo, hi))))
            }
            (Ty::Fx, Ty::Fx) => Some(fixed(Ty::Fx)),
            (Ty::Fx | Ty::Px, Ty::Px) | (Ty::Px, Ty::Fx) => Some(fixed(Ty::Px)),
            _ => None,
        };
        // A value of another kind promotes nothing (03 ▸ `let` and `var`:
        // "no promotion across kinds"): the local keeps its literals' type,
        // which the write is then checked against (review rv29 F9).
        if joined.is_none() && v.is_known() {
            let mut kept = lit.clone();
            kept.ty = current.clone();
            *target = kept.ty.clone();
            if !local.ty.is_known() {
                self.set_local_ty(name.text, kept);
            }
            return;
        }
        if let Some(mut p) = joined {
            p.decl = lit.decl.clone();
            let changed = p.ty != *current;
            match p.decl.clone() {
                // Reported already: its example follows every later write.
                Some(site) if site.is_needed() => {
                    if changed {
                        self.annotation_retyped(&site, &p.ty);
                    }
                }
                Some(site) if changed && lit.read => {
                    self.used_before_widening(&site, write, &p.ty);
                }
                Some(site) if changed => {
                    let cause = write.cause(name.text);
                    self.widened_local(&site, &p.ty, &cause, place.0.range().0);
                }
                _ => {}
            }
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
    Promotable::new(ty, None)
}

/// The literal type of a local initialized with `init` and given `w`, with
/// its literals' range, or None where 03 does not state it.
fn promoted(init: Lit, w: Written) -> Option<Promotable> {
    match init {
        // A fixed-point literal given to an integer local does not promote
        // it (question 202): the walk finds that assignment a mismatch.
        Lit::Int(lo, hi) => {
            let (min, max) = w.int.map_or((lo, hi), |(a, b)| (a.min(lo), b.max(hi)));
            int_holding(min, max).map(|ty| Promotable::new(ty, Some((min, max))))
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
