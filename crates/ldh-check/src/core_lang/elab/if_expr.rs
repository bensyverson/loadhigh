//! The `if` expression (part 12 ▸ Typing, An `if` expression; ▸
//! Positions): its condition is a `Bool`; under `Exactly` or `Bool` the
//! want is pushed into each value, so each is judged as a place would
//! judge it; under `Nothing` the values meet in one type (operands_arms.rs),
//! and under `Integer` or `Unsigned` that one type then meets the want.
//!
//! An `if` whose values are all literals stays a literal until its context
//! types it (rulings ▸ Fifty-ninth round 4): a [`PendingIf`], which `fit`
//! gives the place's type, `operands` its partner's, and the default the
//! smallest type holding every value, each value checked against that
//! type.

use ldh_ir::ast::{Expr as Typed, ExprKind as TKind, Origin, Type};
use ldh_tables::Scalar;

use super::super::tree::Expr;
use super::work::PendingIf;
use super::{Decls, Elab, Lit, Site, Val, Want};

impl<'a> Elab<'a, '_> {
    #[inline(never)]
    pub(super) fn if_expr(
        &mut self,
        e: &Expr<'a>,
        c: &Expr<'a>,
        a: &Expr<'a>,
        b: &Expr<'a>,
        want: &Want,
    ) -> Val {
        let cond = self.check(c, &Want::Bool(Site::condition("if")));
        let v = match want {
            Want::Exactly(..) | Want::Bool(_) => {
                let then = self.check(a, want);
                let otherwise = self.check(b, want);
                let ty = match want {
                    Want::Exactly(t, _) => t.clone(),
                    _ => Type::BOOL,
                };
                self.built(e.origin, Some(ty), cond, (then, otherwise))
            }
            Want::Nothing | Want::Integer(_) | Want::Unsigned(_) => {
                let then = self.synth(a);
                let otherwise = self.synth(b);
                if then.waiting() && otherwise.waiting() {
                    self.pending(e.origin, cond, then, otherwise)
                } else if let (Val::Typed(x), Val::Typed(y)) = (&then, &otherwise)
                    && x.ty != y.ty
                    && let Some(m) = Decls::map_meet(&x.ty, &y.ty)
                {
                    // Two tilesets' handles meet as a bare `map`, as an
                    // array literal's elements do (tile_calls.rs; review
                    // rv58 F2).
                    self.built(e.origin, Some(m), cond, (then, otherwise))
                } else {
                    let (then, otherwise) = self.meet_arms(e.origin, then, otherwise);
                    self.built(e.origin, None, cond, (then, otherwise))
                }
            }
        };
        self.record(e.origin, &v.work());
        match want {
            Want::Integer(_) | Want::Unsigned(_) => self.fit(v, want),
            _ => v,
        }
    }

    /// An `if` of literals, waiting; Unknown after its condition's error.
    fn pending(&mut self, origin: Origin, cond: Val, then: Val, otherwise: Val) -> Val {
        match cond {
            Val::Typed(cond) => Val::Pending(Box::new(PendingIf {
                cond,
                then,
                otherwise,
                origin,
            })),
            Val::Unknown { why, .. } => Val::unknown(origin, why),
            v => {
                let why = self.defect(v.origin(), "a condition left untyped".to_owned());
                Val::unknown(origin, why)
            }
        }
    }

    /// A waiting `if` against `want`: each value judged as the want judges
    /// a literal, in one type.
    #[inline(never)]
    pub(super) fn fit_pending(&mut self, p: PendingIf, want: &Want) -> Val {
        let PendingIf {
            cond,
            then,
            otherwise,
            origin,
        } = p;
        let (one, arm_want) = match want {
            Want::Nothing => {
                return Val::Pending(Box::new(PendingIf {
                    cond,
                    then,
                    otherwise,
                    origin,
                }));
            }
            Want::Exactly(t, _) => (t.clone(), want.clone()),
            Want::Bool(_) => (Type::BOOL, want.clone()),
            Want::Integer(site) | Want::Unsigned(site) => {
                let unsigned = matches!(want, Want::Unsigned(_));
                let lits = PendingIf::literals_of(&then, &otherwise);
                match ints_holding(&lits, unsigned) {
                    Some(s) => (
                        Type::Scalar(s),
                        Want::Exactly(Type::Scalar(s), site.clone()),
                    ),
                    // No one type: each value meets the want on its own,
                    // and is refused there.
                    None => {
                        let then = self.fit(then, want);
                        let otherwise = self.fit(otherwise, want);
                        let v = self.built(origin, None, Val::Typed(cond), (then, otherwise));
                        self.record(origin, &v.work());
                        return v;
                    }
                }
            }
        };
        let then = self.fit(then, &arm_want);
        let otherwise = self.fit(otherwise, &arm_want);
        let v = self.built(origin, Some(one), Val::Typed(cond), (then, otherwise));
        self.record(origin, &v.work());
        v
    }

    /// A waiting `if` with no context: the smallest integer type holding
    /// every value, unsigned where none is negative; fixed point in `fx`
    /// where every value fits, else `px` (03:17).
    #[inline(never)]
    pub(super) fn settle_pending(&mut self, p: PendingIf) -> Val {
        // `none` beside numbers: each refused as a number (review rv64b F6).
        if let Some(why) = self.unsettled_nones(&p) {
            return Val::unknown(p.origin, why);
        }
        let lits = PendingIf::literals_of(&p.then, &p.otherwise);
        let one = default_scalar(&lits);
        let origin = p.origin;
        let v = match one {
            Some(s) => {
                let t = Type::Scalar(s);
                let then = self.fit(p.then, &Want::Exactly(t.clone(), Site::arm("then")));
                let otherwise = self.fit(p.otherwise, &Want::Exactly(t.clone(), Site::arm("else")));
                self.built(origin, Some(t), Val::Typed(p.cond), (then, otherwise))
            }
            // Each value takes its own default, and the pair meets as
            // typed values do.
            None => {
                let (then, otherwise) = (self.settle(p.then), self.settle(p.otherwise));
                let (then, otherwise) = self.meet_arms(origin, then, otherwise);
                self.built(origin, None, Val::Typed(p.cond), (then, otherwise))
            }
        };
        self.record(origin, &v.work());
        v
    }

    /// The typed `if`, of type `ty` (the values' one type when None), or
    /// Unknown when its condition or a value is.
    pub(super) fn built(
        &mut self,
        origin: Origin,
        ty: Option<Type>,
        cond: Val,
        (then, otherwise): (Val, Val),
    ) -> Val {
        match (cond, then, otherwise) {
            (Val::Typed(c), Val::Typed(t), Val::Typed(o)) => {
                let ty = match ty {
                    Some(ty) => ty,
                    None if t.ty == o.ty => t.ty.clone(),
                    None => {
                        let why = self.defect(origin, "an if whose values did not meet".to_owned());
                        return Val::unknown(origin, why);
                    }
                };
                Val::Typed(Typed {
                    ty,
                    origin,
                    kind: TKind::If {
                        cond: Box::new(c),
                        then: Box::new(t),
                        otherwise: Box::new(o),
                    },
                })
            }
            (Val::Unknown { why, .. }, _, _)
            | (_, Val::Unknown { why, .. }, _)
            | (_, _, Val::Unknown { why, .. }) => Val::unknown(origin, why),
            (_, x, _) => {
                // A literal still waiting after its want: no path leaves one.
                let why = self.defect(x.origin(), "a literal left untyped in an if".to_owned());
                Val::unknown(origin, why)
            }
        }
    }
}

impl PendingIf {
    /// The literal values of an `if` whose values are `then` and
    /// `otherwise`, through nested waiting `if`s, by a loop.
    pub fn literals_of(then: &Val, otherwise: &Val) -> Vec<Lit> {
        let mut out = Vec::new();
        let mut stack = vec![otherwise, then];
        while let Some(v) = stack.pop() {
            match v {
                Val::Lit { lit, .. } => out.push(*lit),
                Val::Set(s) => out.extend(s.values.iter().copied()),
                Val::Pending(p) => {
                    stack.push(&p.otherwise);
                    stack.push(&p.then);
                }
                _ => {}
            }
        }
        out
    }
}

/// The one type literals `lits` take with no context: the smallest integer
/// type holding every value, unsigned where none is negative; fixed point
/// in `fx` where every value fits, else `px` (03:17). None where one is
/// `none`, or no integer type holds them all.
pub(super) fn default_scalar(lits: &[Lit]) -> Option<Scalar> {
    if lits.contains(&Lit::None) {
        None
    } else if let Some(s) = ints_holding(lits, false) {
        Some(s)
    } else if lits.iter().any(|l| l.int().is_none()) {
        let in_fx = |l: &Lit| match (l.int(), l.ratio()) {
            (Some(v), _) => v
                .checked_mul(256)
                .is_some_and(|r| (Scalar::Fx.lo()..=Scalar::Fx.hi()).contains(&r)),
            (None, Some(r)) => r.fixed().fits(Scalar::Fx),
            _ => false,
        };
        Some(if lits.iter().all(in_fx) {
            Scalar::Fx
        } else {
            Scalar::Px
        })
    } else {
        None
    }
}

/// The smallest integer type holding every one of `lits`, all integers:
/// unsigned where none is negative (literal_locals.rs ▸ int_holding), and
/// only unsigned where `unsigned`. None where one is no integer, or no
/// type holds them all.
pub(super) fn ints_holding(lits: &[Lit], unsigned: bool) -> Option<Scalar> {
    let values: Option<Vec<i64>> = lits.iter().map(|l| l.int()).collect();
    let values = values?;
    let (lo, hi) = (*values.iter().min()?, *values.iter().max()?);
    let widths = if lo >= 0 {
        [Scalar::U8, Scalar::U16, Scalar::U32]
    } else if unsigned {
        return None;
    } else {
        [Scalar::I8, Scalar::I16, Scalar::I32]
    };
    widths.into_iter().find(|s| s.lo() <= lo && hi <= s.hi())
}
