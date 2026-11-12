//! Value sets: an operation on `if`s of integer literals folded value by
//! value with no limit on how many values (04:84; rulings ▸ Fifty-ninth
//! round 4; review rv46 M8), without the tree of every pair
//! operands_pending.rs builds below its limit.
//!
//! A [`ValueSet`] keeps each distinct value the operation folds to, and the
//! operation itself. It waits as an `if` of literals does: its context
//! judges each value (one fault, one error), and once every value is held
//! it is computed in an integer type holding every operand value and every
//! result, the place's own type where that one does, so the computation
//! never overflows and gives each value exactly; then converted to the
//! place's type, which holds every value. A comparison is computed at once
//! the same way, since its values are `bool`s.
//!
//! Integers only: a fixed-point value's computation would round where the
//! exact fold does not, and a saturating operator's fold takes each pair's
//! own type (rulings ▸ Fifty-first round 9), so both keep the tree, whose
//! cost has no bound for them.

use std::collections::HashSet;

use ldh_ir::ast::{Cast, Check, Conversion, Expr as Typed, ExprKind as TKind, Origin, Type};
use ldh_tables::Scalar;

use super::operands::{At, literals};
use super::work::{SetForm, ValueSet};
use super::{Elab, Lit, Site, Val, Want};

impl<'a> Elab<'a, '_> {
    /// `l op r`, both waiting integer values, at least one an `if` of
    /// literals or a value set: a value set, or a typed `bool` for a
    /// comparison.
    #[inline(never)]
    pub(super) fn fold_set(&mut self, at: &At, l: Val, r: Val) -> Val {
        if at.compares() {
            return self.compute_at_once(at, l, r);
        }
        let (ls, rs) = (leaves(&l), leaves(&r));
        let mut values = Distinct::default();
        for &(a, ao) in &ls {
            for &(b, bo) in &rs {
                match self.fold(at, (a, ao), (b, bo)) {
                    Val::Lit { lit, .. } => values.push(lit),
                    // The first fault stands for the operation.
                    Val::Unknown { why, .. } => return Val::unknown(at.whole, why),
                    v => {
                        let why = self.defect(v.origin(), "a pair folded to no literal".to_owned());
                        return Val::unknown(at.whole, why);
                    }
                }
            }
        }
        Val::Set(Box::new(ValueSet {
            values: values.list,
            form: SetForm::Binary {
                at: at.clone(),
                l,
                r,
            },
            origin: at.whole,
        }))
    }

    /// `-x`, `x` an `if` of literals holding a value set.
    #[inline(never)]
    pub(super) fn negate_set(&mut self, whole: Origin, x: Val) -> Val {
        let mut values = Distinct::default();
        for (v, _) in leaves(&x) {
            match v.int().and_then(i64::checked_neg) {
                Some(n) => values.push(Lit::Int(n)),
                None => {
                    let why = self.literal_overflow(whole);
                    return Val::unknown(whole, why);
                }
            }
        }
        Val::Set(Box::new(ValueSet {
            values: values.list,
            form: SetForm::Neg { x },
            origin: whole,
        }))
    }

    /// `x << n` or `x >> n` by constant `n` (at `count`), `x` an `if` of
    /// integer literals holding a value set: each value shifted as
    /// operands_shift.rs ▸ fold_shift shifts it.
    #[inline(never)]
    pub(super) fn shift_set(&mut self, at: &At, x: Val, (n, count): (i64, Origin)) -> Val {
        let mut values = Distinct::default();
        for (v, vo) in leaves(&x) {
            let one = Val::Lit { lit: v, origin: vo };
            match self.shift(
                at,
                one,
                Val::Lit {
                    lit: Lit::Int(n),
                    origin: count,
                },
            ) {
                Val::Lit { lit, .. } => values.push(lit),
                Val::Unknown { why, .. } => return Val::unknown(at.whole, why),
                v => {
                    let why = self.defect(v.origin(), "a shift folded to no literal".to_owned());
                    return Val::unknown(at.whole, why);
                }
            }
        }
        Val::Set(Box::new(ValueSet {
            values: values.list,
            form: SetForm::Shift {
                at: at.clone(),
                x,
                n,
                count,
            },
            origin: at.whole,
        }))
    }

    /// A value set against `want`: each value judged as the want judges a
    /// literal, the first refusal standing for the set; then computed.
    #[inline(never)]
    pub(super) fn fit_set(&mut self, s: ValueSet, want: &Want) -> Val {
        let (target, judge) = match want {
            Want::Nothing => return Val::Set(Box::new(s)),
            Want::Exactly(t, _) => (t.clone(), want.clone()),
            Want::Bool(_) => (Type::BOOL, want.clone()),
            Want::Integer(site) | Want::Unsigned(site) => {
                let unsigned = matches!(want, Want::Unsigned(_));
                match super::if_expr::ints_holding(&s.values, unsigned) {
                    Some(x) => (
                        Type::Scalar(x),
                        Want::Exactly(Type::Scalar(x), site.clone()),
                    ),
                    None => (Type::Unit, want.clone()),
                }
            }
        };
        for v in &s.values {
            let one = Val::Lit {
                lit: *v,
                origin: s.origin,
            };
            if let Val::Unknown { why, .. } = self.fit(one, &judge) {
                return Val::unknown(s.origin, why);
            }
        }
        let v = self.computed_into(s, &target, &judge);
        self.record(v.origin(), &v.work());
        v
    }

    /// A value set with no context: the smallest type holding every value
    /// (if_expr.rs ▸ default_scalar), as an `if` of literals takes.
    #[inline(never)]
    pub(super) fn settle_set(&mut self, s: ValueSet) -> Val {
        match super::if_expr::default_scalar(&s.values) {
            Some(x) => {
                let site = Site::operand("", "");
                self.fit_set(s, &Want::Exactly(Type::Scalar(x), site))
            }
            // No integer type holds every value: the first such value is
            // refused as a literal no context types is.
            None => {
                let far = s
                    .values
                    .iter()
                    .copied()
                    .find(|v| {
                        v.int()
                            .and_then(|x| super::literal::int_holding(x, false))
                            .is_none()
                    })
                    .unwrap_or(Lit::Int(i64::MAX));
                self.settle(Val::Lit {
                    lit: far,
                    origin: s.origin,
                })
            }
        }
    }

    /// Set `s`, every value of which `target` holds, computed and given
    /// `target`'s type.
    fn computed_into(&mut self, s: ValueSet, target: &Type, want: &Want) -> Val {
        let origin = s.origin;
        if let Type::Optional(inner) = target {
            let inner_want = Want::Exactly((**inner).clone(), Site::operand("", ""));
            let v = self.computed_into(s, inner, &inner_want);
            return self.fit(v, want);
        }
        let mut all = s.values.clone();
        match &s.form {
            SetForm::Binary { l, r, .. } => {
                all.extend(literals(l));
                all.extend(literals(r));
            }
            SetForm::Neg { x } | SetForm::Shift { x, .. } => all.extend(literals(x)),
        }
        let place = scalar_of(target);
        let t = match place {
            Some(p) if p.integer() && all.iter().all(|v| holds(p, *v)) => Some(p),
            _ => super::if_expr::ints_holding(&all, false),
        };
        let Some(t) = t else {
            let why = self.defect(
                origin,
                "no integer type holds a value set's operands".to_owned(),
            );
            return Val::unknown(origin, why);
        };
        let e = match self.computed(s, t) {
            Val::Typed(e) => e,
            v => return v,
        };
        if e.ty == *target {
            return Val::Typed(e);
        }
        // Every value fits the place, so no conversion here changes one.
        let cast = match target {
            Type::Scalar(x) if *x != Scalar::Bool => Cast::Number,
            Type::Index(..) => Cast::IntIndex,
            Type::Row(..) => Cast::IntRow,
            _ => return self.fit(Val::Typed(e), want),
        };
        Val::Typed(Typed {
            ty: target.clone(),
            origin,
            kind: TKind::Convert {
                conversion: Conversion::Cast {
                    cast,
                    check: Check::Unchecked,
                },
                value: Box::new(e),
            },
        })
    }

    /// Set `s` computed in integer type `t`, which holds every operand
    /// value and every result.
    fn computed(&mut self, s: ValueSet, t: Scalar) -> Val {
        let w = Want::Exactly(Type::Scalar(t), Site::operand("", ""));
        match s.form {
            SetForm::Binary { at, l, r } => {
                let (l, r) = (self.fit(l, &w), self.fit(r, &w));
                self.arith(&at, l, r)
            }
            SetForm::Neg { x } => {
                let x = self.fit(x, &w);
                self.negate(s.origin, x)
            }
            SetForm::Shift { at, x, n, count } => {
                let x = self.fit(x, &w);
                let n = Val::Lit {
                    lit: Lit::Int(n),
                    origin: count,
                };
                self.shift(&at, x, n)
            }
        }
    }

    /// A comparison of waiting integer values: computed in the one type
    /// holding every value of both sides.
    fn compute_at_once(&mut self, at: &At, l: Val, r: Val) -> Val {
        let mut all = literals(&l);
        all.extend(literals(&r));
        let Some(t) = super::if_expr::ints_holding(&all, false) else {
            let why = self.defect(
                at.whole,
                "no integer type holds a comparison's values".to_owned(),
            );
            return Val::unknown(at.whole, why);
        };
        let w = Want::Exactly(Type::Scalar(t), Site::operand(&at.text, at.misuse()));
        let (l, r) = (self.fit(l, &w), self.fit(r, &w));
        self.arith(at, l, r)
    }
}

/// Each distinct literal value of waiting `v`, with the origin of its
/// first occurrence (a value set's values at the set's origin).
fn leaves(v: &Val) -> Vec<(Lit, Origin)> {
    let mut out: Vec<(Lit, Origin)> = Vec::new();
    let mut seen = HashSet::new();
    let mut stack = vec![v];
    while let Some(v) = stack.pop() {
        match v {
            Val::Lit { lit, origin } => {
                if seen.insert(*lit) {
                    out.push((*lit, *origin));
                }
            }
            Val::Set(s) => {
                for lit in &s.values {
                    if seen.insert(*lit) {
                        out.push((*lit, s.origin));
                    }
                }
            }
            Val::Pending(p) => {
                stack.push(&p.otherwise);
                stack.push(&p.then);
            }
            _ => {}
        }
    }
    out
}

/// Each distinct value once, in the order first seen; hashed, since a
/// product of two wide `if`s can fold to tens of thousands of values.
#[derive(Default)]
struct Distinct {
    list: Vec<Lit>,
    seen: HashSet<Lit>,
}

impl Distinct {
    fn push(&mut self, lit: Lit) {
        if self.seen.insert(lit) {
            self.list.push(lit);
        }
    }
}

/// The number type a literal into `t` takes: its own, an `Index`'s or a
/// `Row`'s integer.
fn scalar_of(t: &Type) -> Option<Scalar> {
    match t {
        Type::Scalar(s) if *s != Scalar::Bool => Some(*s),
        Type::Index(_, w) | Type::Row(_, w) => Some(w.scalar()),
        _ => None,
    }
}

/// Whether integer type `s` holds integer value `v`.
fn holds(s: Scalar, v: Lit) -> bool {
    v.int().is_some_and(|x| (s.lo()..=s.hi()).contains(&x))
}
