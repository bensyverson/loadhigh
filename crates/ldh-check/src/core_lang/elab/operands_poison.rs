//! An operand beside poison (design part 12 ▸ Unknown is poison): where
//! one side of an operator is Unknown, the other is judged alone, and
//! refused where no partner could make it right (a `bool` under `+` or
//! `<`, a non-integer under `&` or `%`, a shift's value or count), so a
//! failed global, parameter or field silences only what depends on it
//! (review rv76 F4). Equality depends on its partner, so it says nothing,
//! and neither does a waiting literal, which takes its partner's type.

use ldh_ir::ast::{Expr as Typed, Type};
use ldh_syntax::ast::BinOp as SOp;

use super::operands::{At, number};
use super::operands_pair::{as_integer, refused_bits};
use super::operands_report::shown;
use super::{Elab, Reported, Val};

impl<'a> Elab<'a, '_> {
    /// Judges the side of `l` and `r` that is typed where the other is
    /// Unknown, alone, under `at`'s operator (not a shift).
    pub(super) fn beside_poison(&mut self, at: &At, l: &Val, r: &Val) {
        if let Some(known) = known_beside_poison(l, r) {
            let _ = self.operand_alone(at, known);
        }
    }

    /// `e`, an operand of `at`'s operator whose partner is Unknown or
    /// absent: D-TYPE-MISMATCH where its type is under no row of that
    /// operator whatever the partner (04 §6), worded as a known partner's
    /// refusal less the partner. None where some partner would do.
    pub(super) fn operand_alone(&mut self, at: &At, e: &Typed) -> Option<Reported> {
        if at.equality() || e.ty == Type::Error {
            return None;
        }
        let e = as_integer(e.clone());
        if at.bitwise() || at.op == SOp::Rem {
            return refused_bits(at, &e.ty).then(|| self.not_an_integer(&at.text, &e));
        }
        let vector = matches!(e.ty, Type::V2 | Type::Vel2 | Type::Dir);
        if number(&e.ty) || (vector && !at.compares()) {
            return None;
        }
        let got = self.decls.name(&shown(&e));
        let remedy = format!("{} takes no {got}: write a number on both sides", at.text);
        Some(self.operand_mismatch(at, &e, "a number", &got, remedy))
    }

    /// A shift's typed side beside an Unknown one, judged alone: a value
    /// that is no integer, a count that is no unsigned integer. A constant
    /// count is judged against the value's width, which poison hides.
    pub(super) fn shift_beside_poison(&mut self, at: &At, l: &Val, r: &Val) {
        match (l, r) {
            (Val::Typed(v), Val::Unknown { .. }) if v.ty != Type::Error => {
                let v = as_integer(v.clone());
                if !matches!(v.ty, Type::Scalar(s) if s.integer()) {
                    self.not_an_integer(&at.text, &v);
                }
            }
            (Val::Unknown { .. }, Val::Typed(c))
                if c.ty != Type::Error && self.constant_value(c).is_none() =>
            {
                let _ = self.count(at, c.clone());
            }
            _ => {}
        }
    }
}

/// The typed one of `l` and `r` where the other is Unknown.
pub(super) fn known_beside_poison<'v>(l: &'v Val, r: &'v Val) -> Option<&'v Typed> {
    match (l, r) {
        (Val::Typed(e), Val::Unknown { .. }) | (Val::Unknown { .. }, Val::Typed(e)) => Some(e),
        _ => None,
    }
}
