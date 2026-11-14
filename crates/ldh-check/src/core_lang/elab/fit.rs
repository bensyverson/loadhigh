//! `fit(value, want)` (design part 12 ▸ Typing, judge 1): the one place a
//! value meets a place. It owns D-TYPE-MISMATCH, D-NARROWING,
//! D-LITERAL-RANGE into a place, W-INEXACT-LITERAL, question 213's
//! fixed-point-in-an-integer remedy, D-OPTIONAL-RESULT and
//! D-EMIT-MISMATCH, and inserts every implicit conversion as a node: a
//! literal given its type (fit_literal.rs); an integer widened into any
//! integer holding all its values (rulings ▸ Fifty-ninth round 1), `fx`
//! into `px`, an `Index` or `Row` read as its integer, a `vel2` into a
//! `v2`, `K` into `K?`, a row where its record is expected (fit_typed.rs).

use ldh_ir::ast::{Conversion, Expr as Typed, ExprKind as TKind, Hidden, Link, Origin, Type};

use super::{Elab, Val, Want};

impl<'a> Elab<'a, '_> {
    /// `v` against `want`: under `Nothing` unchanged (a literal still
    /// waiting); an Unknown stays Unknown, judged no further.
    pub fn fit(&mut self, v: Val, want: &Want) -> Val {
        match (v, want) {
            // A call of no result is no value even with no want
            // (D-NO-RESULT, fit_typed.rs).
            (Val::Typed(e), Want::Nothing) if e.ty == Type::Unit => self.fit_typed(e, want),
            (v, Want::Nothing) => v,
            (v @ Val::Unknown { .. }, _) => v,
            (Val::Lit { lit, origin }, want) => self.fit_literal(lit, origin, want),
            (Val::Pending(p), want) => self.fit_pending(*p, want),
            (Val::Set(s), want) => self.fit_set(*s, want),
            (Val::Typed(e), want) => self.fit_typed(e, want),
        }
    }
}

/// `value` converted to `ty` by `conversion`, a hidden node: its operand
/// keeps the CST link, so the side tables record the operand's own type.
pub(super) fn convert(value: Typed, conversion: Conversion, ty: Type) -> Typed {
    Typed {
        ty,
        origin: hidden(value.origin),
        kind: TKind::Convert {
            conversion,
            value: Box::new(value),
        },
    }
}

fn hidden(o: Origin) -> Origin {
    Origin {
        link: Link::Hidden(Hidden::Conversion),
        ..o
    }
}
