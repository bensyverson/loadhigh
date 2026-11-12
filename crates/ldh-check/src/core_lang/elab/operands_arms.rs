//! `operands` for an `if` expression's two values under `Nothing` (part 12
//! ▸ Typing, An `if` expression): they meet in one type, the way an
//! operator's operands do. One type for two values of that type, a literal
//! adapting to its typed partner; two numbers of two types are
//! D-MIXED-TYPES, worded for an `if` (its remedy casts one value), and any
//! other pair D-TYPE-MISMATCH at the second. Two literals stay waiting
//! (if_expr.rs).

use ldh_diag::Code;
use ldh_ir::ast::{Expr as Typed, Origin, Type};
use ldh_tables::Scalar;

use super::report::{Expected, Shape};
use super::{Elab, Reported, Site, Val, Want, Work};

impl<'a> Elab<'a, '_> {
    /// The `if`'s two values, synthesized, met in one type.
    #[inline(never)]
    pub(super) fn meet_arms(&mut self, whole: Origin, x: Val, y: Val) -> (Val, Val) {
        match (x, y) {
            (x @ Val::Unknown { .. }, y) | (x, y @ Val::Unknown { .. }) => (x, y),
            (Val::Typed(x), Val::Typed(y)) if x.ty == y.ty => (Val::Typed(x), Val::Typed(y)),
            (Val::Typed(x), Val::Typed(y)) => {
                let why = self.arms_mixed(whole, &x, &y);
                (Val::Typed(x), Val::unknown(y.origin, why))
            }
            (Val::Typed(x), y) => {
                let want = Want::Exactly(x.ty.clone(), Site::arm("else"));
                let y = self.fit(y, &want);
                (Val::Typed(x), y)
            }
            (x, Val::Typed(y)) => {
                let want = Want::Exactly(y.ty.clone(), Site::arm("then"));
                let x = self.fit(x, &want);
                (x, Val::Typed(y))
            }
            // Two waiting values: each its default (if_expr.rs settles a
            // waiting `if` so, after `none`).
            (x, y) => {
                let (x, y) = (self.settle(x), self.settle(y));
                match (x, y) {
                    (x @ Val::Typed(_), y @ Val::Typed(_)) => self.meet_arms(whole, x, y),
                    pair => pair,
                }
            }
        }
    }

    /// Two values of different types: D-MIXED-TYPES for two numbers, as
    /// for an operator's operands (part 12: an `if` operand of two types
    /// becomes D-MIXED-TYPES); D-TYPE-MISMATCH at the second otherwise.
    fn arms_mixed(&mut self, whole: Origin, x: &Typed, y: &Typed) -> Reported {
        let number = |t: &Type| matches!(t, Type::Scalar(s) if *s != Scalar::Bool);
        if !(number(&x.ty) && number(&y.ty)) {
            let want = Expected::Type(&x.ty);
            let got = Work::Known(y.ty.clone());
            let repair = self.repair(want, &got);
            let shape = Shape::of(&y.kind);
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
        let expr = self.text(whole);
        let d = self
            .catalog(
                Code::MixedTypes,
                whole,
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
