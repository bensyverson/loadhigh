//! The `if` expression (part 12 ▸ Typing, An `if` expression; ▸
//! Positions): its condition is a `Bool`; under `Exactly` or `Bool` the
//! want is pushed into each value, so each is judged as a place would
//! judge it; under `Nothing` the values meet in one type ([`Elab::join`]),
//! and under `Integer` or `Unsigned` that one type then meets the want.
//!
//! The join is the minimal one this leaf needs, and belongs to `operands`
//! (leaf 3mBbIM) once it exists: one type for two values of that type, a
//! literal adapting to a typed partner, two literals in the smallest type
//! holding both. Any other pair is refused.

use ldh_diag::Code;
use ldh_ir::ast::{Expr as Typed, ExprKind as TKind, Origin, Type};
use ldh_tables::Scalar;

use super::super::tree::Expr;
use super::report::Shape;
use super::{Elab, Lit, Site, Val, Want};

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
                self.built(e, Some(ty), cond, (then, otherwise))
            }
            Want::Nothing | Want::Integer(_) | Want::Unsigned(_) => {
                let then = self.synth(a);
                let otherwise = self.synth(b);
                let (then, otherwise) = self.join(e.origin, then, otherwise);
                self.built(e, None, cond, (then, otherwise))
            }
        };
        self.record(e.origin, &v.work());
        match want {
            Want::Integer(_) | Want::Unsigned(_) => self.fit(v, want),
            _ => v,
        }
    }

    /// The `if`'s two values, synthesized, met in one type.
    fn join(&mut self, whole: Origin, x: Val, y: Val) -> (Val, Val) {
        match (x, y) {
            (x @ Val::Unknown { .. }, y) | (x, y @ Val::Unknown { .. }) => (x, y),
            (Val::Typed(x), Val::Typed(y)) if x.ty == y.ty => (Val::Typed(x), Val::Typed(y)),
            (Val::Typed(x), Val::Typed(y)) => {
                let why = self.mixed(whole, &x, &y);
                (Val::Typed(x), Val::unknown(y.origin, why))
            }
            (Val::Typed(x), y @ Val::Lit { .. }) => {
                let want = Want::Exactly(x.ty.clone(), Site::arm("else"));
                let y = self.fit(y, &want);
                (Val::Typed(x), y)
            }
            (x @ Val::Lit { .. }, Val::Typed(y)) => {
                let want = Want::Exactly(y.ty.clone(), Site::arm("then"));
                let x = self.fit(x, &want);
                (x, Val::Typed(y))
            }
            (x @ Val::Lit { .. }, y @ Val::Lit { .. }) => self.join_literals(whole, x, y),
        }
    }

    /// Two literals: integers in the smallest type holding both, fixed
    /// point (or an integer beside it) in `fx`, else `px`.
    fn join_literals(&mut self, whole: Origin, x: Val, y: Val) -> (Val, Val) {
        let lit = |v: &Val| match v {
            Val::Lit { lit, .. } => *lit,
            _ => unreachable!("join_literals takes two literals"),
        };
        let one = match (lit(&x), lit(&y)) {
            (Lit::Int(a), Lit::Int(b)) => holding(a.min(b), a.max(b)),
            (Lit::None, _) | (_, Lit::None) => None,
            (a, b) => {
                let fx = |l: Lit| match l {
                    Lit::Int(v) => v
                        .checked_mul(256)
                        .is_some_and(|r| (Scalar::Fx.lo()..=Scalar::Fx.hi()).contains(&r)),
                    Lit::Fixed(f) => f.fits(Scalar::Fx),
                    Lit::None => false,
                };
                Some(if fx(a) && fx(b) {
                    Scalar::Fx
                } else {
                    Scalar::Px
                })
            }
        };
        match one {
            Some(s) => {
                let want = Want::Exactly(Type::Scalar(s), Site::arm("then"));
                let x = self.fit(x, &want);
                let want = Want::Exactly(Type::Scalar(s), Site::arm("else"));
                (x, self.fit(y, &want))
            }
            // No one type: each value takes its own default, and the pair
            // is refused if those differ.
            None => {
                let (x, y) = (self.settle(x), self.settle(y));
                self.join(whole, x, y)
            }
        }
    }

    /// Two values of different types: D-MIXED-TYPES for two numbers, as
    /// for an operator's operands (part 12: an `if` operand of two types
    /// becomes D-MIXED-TYPES); D-TYPE-MISMATCH at the second otherwise.
    fn mixed(&mut self, whole: Origin, x: &Typed, y: &Typed) -> super::Reported {
        let number = |t: &Type| matches!(t, Type::Scalar(s) if *s != Scalar::Bool);
        if !(number(&x.ty) && number(&y.ty)) {
            let want = super::report::Expected::Type(&x.ty);
            let repair = self.repair(want, &super::Work::Known(y.ty.clone()));
            let shape = Shape::of(&y.kind);
            let got = super::Work::Known(y.ty.clone());
            return self.mismatch(want, &got, y.origin, &Site::arm("else"), (repair, shape));
        }
        let (xt, yt) = (self.decls.name(&x.ty), self.decls.name(&y.ty));
        let (xs, ys) = (self.text(x.origin), self.text(y.origin));
        // The narrower value is cast to the wider one's type.
        let (cast, to) = if scalar_bits(&x.ty) <= scalar_bits(&y.ty) {
            (cast_text(xs, Shape::of(&x.kind)), yt.as_str())
        } else {
            (cast_text(ys, Shape::of(&y.kind)), xt.as_str())
        };
        let fix = format!("write a cast in one value, so both are one type: {cast} as {to}");
        let origin = whole;
        let expr = self.text(origin);
        let d = self
            .catalog(
                Code::MixedTypes,
                origin,
                &[
                    ("expr", expr),
                    ("a_ty", &xt),
                    ("a", xs),
                    ("b_ty", &yt),
                    ("b", ys),
                    ("fix", "a cast"),
                ],
            )
            .with_remedy(fix);
        self.report(d)
    }
}

fn scalar_bits(t: &Type) -> u32 {
    match t {
        Type::Scalar(s) => s.bits(),
        _ => 0,
    }
}

fn cast_text(text: &str, shape: Shape) -> String {
    match shape {
        Shape::Tight => text.to_owned(),
        _ => format!("({text})"),
    }
}

/// The smallest integer type holding `lo..=hi`, unsigned when `lo` is not
/// negative (literal_locals.rs ▸ int_holding).
fn holding(lo: i64, hi: i64) -> Option<Scalar> {
    let widths = if lo >= 0 {
        [Scalar::U8, Scalar::U16, Scalar::U32]
    } else {
        [Scalar::I8, Scalar::I16, Scalar::I32]
    };
    widths.into_iter().find(|s| s.lo() <= lo && hi <= s.hi())
}

impl Elab<'_, '_> {
    /// The typed `if`, of type `ty` (the values' one type when None), or
    /// Unknown when its condition or a value is.
    fn built(
        &mut self,
        e: &Expr<'_>,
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
                        let why =
                            self.defect(e.origin, "an if whose values did not meet".to_owned());
                        return Val::unknown(e.origin, why);
                    }
                };
                Val::Typed(Typed {
                    ty,
                    origin: e.origin,
                    kind: TKind::If {
                        cond: Box::new(c),
                        then: Box::new(t),
                        otherwise: Box::new(o),
                    },
                })
            }
            (Val::Unknown { why, .. }, _, _)
            | (_, Val::Unknown { why, .. }, _)
            | (_, _, Val::Unknown { why, .. }) => Val::unknown(e.origin, why),
            (_, x, _) => {
                // A literal still waiting after its want: no path leaves one.
                let why = self.defect(x.origin(), "a literal left untyped in an if".to_owned());
                Val::unknown(e.origin, why)
            }
        }
    }
}
