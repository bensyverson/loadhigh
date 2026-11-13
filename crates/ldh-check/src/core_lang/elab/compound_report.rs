//! A compound assignment's refusals, worded as today's checker words each
//! (mixed_types.rs ▸ compound_value). `x op= e` is `x = x op e`, so the
//! rule is the core form's: D-MIXED-TYPES where `x` and `e` do not meet,
//! and at the store the core form's code, D-NARROWING for a `px` into an
//! `fx` and D-TYPE-MISMATCH for a `v2` into a `vel2` (rulings ▸
//! Sixty-seventh round 2). The compound operator's origin supplies only the
//! span and the wording (rulings ▸ Fifty-fourth round 1; part 12 ▸
//! Origins): the remedy converts the right side, never the place, since
//! `(n as u16) -= w` is no statement.

use ldh_diag::Code;
use ldh_ir::ast::{
    BinaryOp, Conversion, Expr as Typed, ExprKind as TKind, Hidden, Link, Origin, Type, WrapOp,
};
use ldh_syntax::ast::BinOp as SOp;
use ldh_tables::BinOp;

use super::operands::At;
use super::{Elab, Site, Val};
use crate::ty::{Ty, component, scaled};

/// Whether `o` is the operator the desugarer made of a compound
/// assignment `x op= e` (desugar/assign.rs ▸ stored).
pub(super) fn is_compound(o: Origin) -> bool {
    o.link == Link::Hidden(Hidden::CompoundOperator)
}

impl<'a> Elab<'a, '_> {
    /// The store of compound assignment `e` (`x op e`, made by the
    /// desugarer) into its place of type `t`, where the result's type is
    /// not the place's: a `px` into an `fx` is D-NARROWING, a `v2` into a
    /// `vel2` D-TYPE-MISMATCH, as `x = x op e` is, in the compound wording
    /// (`f += p gives px, and f is an fx`). None for any other pair, which
    /// the plain store judges.
    pub(super) fn compound_store(&mut self, e: &Typed, t: &Type, site: &Site) -> Option<Val> {
        let code = match (&e.ty, t) {
            (Type::Scalar(ldh_tables::Scalar::Px), Type::Scalar(ldh_tables::Scalar::Fx)) => {
                Code::Narrowing
            }
            (Type::V2, Type::Vel2) => Code::TypeMismatch,
            _ => return None,
        };
        let TKind::Binary { op, lhs, rhs, .. } = &e.kind else {
            return None;
        };
        let (place, value) = (written(lhs), written(rhs));
        let value_at = self.parenthesized_origin(value.origin);
        let p = self.text(place.origin).to_owned();
        let op_text = self.op_text(SOp::Add, place.origin, value_at);
        let (got, want) = (self.decls.name(&e.ty), self.decls.name(t));
        let article = if want.starts_with(['a', 'e', 'i', 'o', 'f']) {
            "an"
        } else {
            "a"
        };
        let scales = matches!(
            op,
            BinaryOp::Arith(BinOp::Mul | BinOp::Div) | BinaryOp::Wrap(WrapOp::Mul)
        );
        let remedy = if *t == Type::Vel2 && scales {
            // Scaled by a scalar of another fixed point: the scalar
            // converts, not the vector (review rv36 F7).
            format!(
                "write {p} {op_text} {} (interpreter-checked)",
                self.cast_written(value, "fx")
            )
        } else if *t == Type::Vel2 {
            let cast = self.scalar_cast(value);
            crate::vector_arith::sum_remedy((&p, &op_text), (&want, &got), cast)
        } else {
            format!(
                "write {p} {op_text} {} (interpreter-checked)",
                self.cast_written(value, &want)
            )
        };
        let at = Origin {
            span: site.stmt.unwrap_or(e.origin.span),
            ..e.origin
        };
        let mut args = vec![
            ("expr", self.text(e.origin)),
            ("got", got.as_str()),
            ("place", p.as_str()),
            ("article", article),
            ("want", want.as_str()),
        ];
        if code == Code::Narrowing {
            // D-NARROWING's remedy has holes; this one replaces it.
            args.extend([("to", want.as_str()), ("clamp", "")]);
        }
        let d = self.catalog_also(code, at, &args).with_remedy(remedy);
        let why = self.report(d);
        Some(Val::unknown(e.origin, why))
    }

    /// D-MIXED-TYPES's remedy for compound assignment `at`, whose place
    /// `l` and value `r` do not meet: the value converted to the place's
    /// type (its component's, for a vector place), interpreter-checked
    /// where the conversion may lose; a fixed-point value into an integer
    /// place names both conversions, `n += round(f) as u8, or n += f as u8
    /// to floor` (question 213; review rv36 F6). The second is a whole
    /// remedy that replaces the first: a fixed-point literal's, `write an
    /// integer: 0.5 rounds to 1`.
    pub(super) fn compound_mixed_fix(
        &self,
        at: &At,
        l: &Typed,
        r: &Typed,
    ) -> (String, Option<String>) {
        let (place, value) = (written(l), written(r));
        let p = self.text(place.origin);
        let op = at.text.as_str();
        let e = self.text(self.parenthesized_origin(value.origin));
        let place_ty = self.decls.old(&l.ty);
        let v = self.decls.old(&r.ty);
        let to = if scaled(&place_ty) {
            component(&place_ty)
        } else {
            place_ty
        };
        let literal = matches!(value.kind, TKind::Const(_)) && value.origin.cst_key().is_some();
        if let Ty::Int(t) = &to
            && matches!(v, Ty::Fx | Ty::Px)
        {
            let remedy = literal.then(|| crate::mismatch::literal_remedy(e, *t));
            let floor = self.cast_written(value, &t.to_string());
            let fix = format!("{p} {op} round({e}) as {t}, or {p} {op} {floor} to floor");
            return (fix, remedy);
        }
        let checked = match (&to, &v) {
            (Ty::Int(t), Ty::Int(f)) => !f.fits_in(*t),
            (t, Ty::Int(f)) => !crate::mixed_types::to_fixed(*f, t).1.is_empty(),
            _ => true,
        };
        let to = to.to_string();
        if checked {
            let cast = self.cast_written(value, &to);
            return (format!("{p} {op} {cast} (interpreter-checked)"), None);
        }
        // A cast that loses nothing goes on the value's leaves (04
        // Revision 87; review rv36 F5).
        let on_leaves = self.leaves(r, &to, 0);
        let cast = if on_leaves == self.cast_whole(r, &to) {
            self.cast_written(value, &to)
        } else {
            on_leaves
        };
        (format!("{p} {op} {cast}"), None)
    }

    /// Where `value` scales a vector by a `px` (`vel * p`), the value
    /// written with that scalar cast to `fx`, `vel * (p as fx)`, as today's
    /// checker writes it (vector_arith.rs ▸ scalar_cast; review rv58 F10).
    fn scalar_cast(&self, value: &Typed) -> Option<String> {
        let TKind::Binary { op, lhs, rhs, .. } = &value.kind else {
            return None;
        };
        let scales = matches!(
            op,
            BinaryOp::Arith(BinOp::Mul | BinOp::Div) | BinaryOp::Wrap(WrapOp::Mul)
        );
        if !scales || self.parenthesized_origin(value.origin) != value.origin {
            return None;
        }
        let (l, r) = (written(lhs), written(rhs));
        let vector = |t: &Type| matches!(t, Type::V2 | Type::Vel2);
        let px = |t: &Type| *t == Type::Scalar(ldh_tables::Scalar::Px);
        let scalar = match (vector(&l.ty), vector(&r.ty)) {
            (true, false) if px(&r.ty) => r,
            (false, true) if px(&l.ty) => l,
            _ => return None,
        };
        let at = self.parenthesized_origin(scalar.origin);
        let range = |o: Origin| (o.span.start as usize, o.span.end as usize);
        let src = self.files[value.origin.file.0 as usize].source();
        let (start, end) = range(value.origin);
        crate::vector_arith::with_scalar_cast(
            src.get(start..end)?,
            (range(value.origin), range(at)),
            self.text(at),
            "fx",
        )
    }

    /// `e` as written followed by `as to`, parenthesized where it is an
    /// operation written bare (mixed_types.rs ▸ compound_value ▸ whole).
    fn cast_written(&self, e: &Typed, to: &str) -> String {
        let at = self.parenthesized_origin(e.origin);
        let text = self.text(at);
        let operation = matches!(
            e.kind,
            TKind::Binary { .. }
                | TKind::Unary { .. }
                | TKind::If { .. }
                | TKind::Is { .. }
                | TKind::Convert {
                    conversion: Conversion::Cast { .. },
                    ..
                }
        );
        if operation && at == e.origin {
            format!("({text}) as {to}")
        } else {
            format!("{text} as {to}")
        }
    }
}

/// `e` without the conversions `operands` inserted around it, which have
/// no text of their own.
fn written(e: &Typed) -> &Typed {
    match &e.kind {
        TKind::Convert { conversion, value } if !matches!(conversion, Conversion::Cast { .. }) => {
            written(value)
        }
        _ => e,
    }
}
