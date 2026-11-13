//! `operands` for an `if` expression's two values under `Nothing` (part 12
//! ▸ Typing, An `if` expression): they meet in one type, the way an
//! operator's operands do: by the rows' one-type rule (`fx` with `px` is
//! `px`, `v2` with `vel2` a `v2`, an index its integer), a literal adapting
//! to its typed partner; two numbers that do not meet are
//! D-MIXED-TYPES, worded for an `if` (its remedy writes the `if` with its
//! casts), and any
//! other pair D-TYPE-MISMATCH at the second. Two literals stay waiting
//! (if_expr.rs).

use ldh_diag::Code;
use ldh_ir::ast::{Conversion, Expr as Typed, Origin, Type};
use ldh_tables::{BinOp, Scalar, one_type};

use super::fit::convert;
use super::operands_pair::as_integer;
use super::report::{Expected, Shape};
use super::{Elab, Reported, Site, Val, Want, Work};
use crate::mixed_types::casts;

impl<'a> Elab<'a, '_> {
    /// The `if`'s two values, synthesized, met in one type.
    #[inline(never)]
    pub(super) fn meet_arms(&mut self, whole: Origin, x: Val, y: Val) -> (Val, Val) {
        match (x, y) {
            (x @ Val::Unknown { .. }, y) | (x, y @ Val::Unknown { .. }) => (x, y),
            (Val::Typed(x), Val::Typed(y)) if x.ty == y.ty => (Val::Typed(x), Val::Typed(y)),
            // A chain's optional value in one arm makes the `if` optional
            // (03 ▸ Optional references, Revision 83): the other value meets
            // its value type and is made optional.
            (Val::Typed(x), y) if chained_partner(&x.ty, &y) => {
                let y = self.optional_arm(&x.ty, y, "else");
                (Val::Typed(x), y)
            }
            (x, Val::Typed(y)) if chained_partner(&y.ty, &x) => {
                let x = self.optional_arm(&y.ty, x, "then");
                (x, Val::Typed(y))
            }
            (Val::Typed(x), Val::Typed(y)) => match arms_type(&x.ty, &y.ty) {
                Some(t) => (Val::Typed(into(x, &t)), Val::Typed(into(y, &t))),
                None => {
                    let why = self.arms_mixed(whole, &x, &y);
                    (Val::Typed(x), Val::unknown(y.origin, why))
                }
            },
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

    /// Arm `v` (`which`) beside a chain's optional value of type `opt`:
    /// met with its value type, then made optional.
    fn optional_arm(&mut self, opt: &Type, v: Val, which: &str) -> Val {
        let Type::Optional(inner) = opt else {
            return v;
        };
        let met = match v {
            Val::Typed(e) if e.ty == **inner => Val::Typed(e),
            Val::Typed(e) => match arms_type(&e.ty, inner) {
                Some(t) if t == **inner => Val::Typed(into(e, inner)),
                _ => self.fit(
                    Val::Typed(e),
                    &Want::Exactly((**inner).clone(), Site::arm(which)),
                ),
            },
            v => self.fit(v, &Want::Exactly((**inner).clone(), Site::arm(which))),
        };
        match met {
            Val::Typed(e) => Val::Typed(convert(e, Conversion::Some, opt.clone())),
            v => v,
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
        let fix = self.arms_remedy(whole, x, y);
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

    /// The remedy for an `if` whose numeric values `x` and `y` do not
    /// meet: the `if` written with each value cast as an operator's operand
    /// would be (mixed_types.rs ▸ casts), marked interpreter-checked where a
    /// cast may lose (08: a remedy is code the reader can write).
    fn arms_remedy(&self, whole: Origin, x: &Typed, y: &Typed) -> String {
        let c = casts(&self.decls.old(&x.ty), &self.decls.old(&y.ty));
        let side = |e: &Typed, to: Option<&str>| match to {
            Some(t) => format!(
                "{} as {t}",
                cast_text(self.text(e.origin), Shape::of(&e.kind))
            ),
            None => self.text(e.origin).to_owned(),
        };
        let (xs, ys) = (side(x, c.a.as_deref()), side(y, c.b.as_deref()));
        match self.rewritten(whole, &[(x.origin, &xs), (y.origin, &ys)]) {
            Some(written) => format!("write {written}{}", c.note),
            None => format!("write {xs} and {ys}, so both are one type{}", c.note),
        }
    }

    /// The text of `whole` with each origin of `parts`, in source order
    /// and inside it, replaced by its text; None where one is not.
    fn rewritten(&self, whole: Origin, parts: &[(Origin, &str)]) -> Option<String> {
        let src = self.files[whole.file.0 as usize].source();
        let (start, end) = trimmed(src, whole)?;
        let mut out = String::new();
        let mut at = start;
        for (o, text) in parts {
            let (s, e) = trimmed(src, *o)?;
            if o.file != whole.file || s < at || e > end {
                return None;
            }
            out.push_str(&src[at..s]);
            out.push_str(text);
            at = e;
        }
        out.push_str(&src[at..end]);
        Some(out)
    }
}

/// The byte range of `o`'s text in `src`, its surrounding blanks dropped.
fn trimmed(src: &str, o: Origin) -> Option<(usize, usize)> {
    let (s, e) = (o.span.start as usize, o.span.end as usize);
    let text = src.get(s..e)?;
    let lead = text.len() - text.trim_start().len();
    let trail = text.len() - text.trim_end().len();
    (lead + trail < text.len()).then_some((s + lead, e - trail))
}

/// The one type values of types `a` and `b` meet in by the operator rows'
/// one-type rule (04 §6, as operands_pair.rs meets two operands): an index
/// or row is its integer, `fx` with `px` is `px` (04:72), `v2` with `vel2`
/// a `v2` (04:79); None where they do not meet.
fn arms_type(a: &Type, b: &Type) -> Option<Type> {
    let integer = |t: &Type| match t {
        Type::Index(_, w) | Type::Row(_, w) => Type::Scalar(w.scalar()),
        t => t.clone(),
    };
    let (a, b) = (integer(a), integer(b));
    match (&a, &b) {
        _ if a == b => Some(a),
        (Type::Scalar(x), Type::Scalar(y)) if *x != Scalar::Bool && *y != Scalar::Bool => {
            one_type::common(BinOp::Add, *x, *y).ok().map(Type::Scalar)
        }
        (Type::V2 | Type::Vel2, Type::V2 | Type::Vel2) => Some(Type::V2),
        _ => None,
    }
}

/// Whether `t` is a chain's optional value and `other`, the other arm, is
/// neither `none` nor already optional, so it meets `t`'s value type.
fn chained_partner(t: &Type, other: &Val) -> bool {
    super::fit_typed::chained_value(t).is_some()
        && match other {
            Val::Typed(e) => !matches!(e.ty, Type::Optional(_)),
            Val::Lit { lit, .. } => *lit != super::Lit::None,
            Val::Unknown { .. } => false,
            _ => true,
        }
}

/// `e` converted to `t`, the one type `arms_type` gave it.
fn into(e: Typed, t: &Type) -> Typed {
    let e = if e.ty == *t { e } else { as_integer(e) };
    match (&e.ty, t) {
        (a, b) if a == b => e,
        (Type::Vel2, Type::V2) => convert(e, Conversion::Vel2ToV2, Type::V2),
        _ => convert(e, Conversion::Widen, t.clone()),
    }
}

fn cast_text(text: &str, shape: Shape) -> String {
    match shape {
        Shape::Tight => text.to_owned(),
        _ => format!("({text})"),
    }
}
