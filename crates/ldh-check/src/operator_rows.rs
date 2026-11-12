//! An operator applied to two known types that 04 §6's tables give no row
//! (`b * 2` on a `bool`, `m + 1` on an enum, `pos % pos`, `m < m`) is
//! D-TYPE-MISMATCH naming both types and the operator (rulings ▸
//! Fifty-first round 6, question 368 (a)). Pairs with a row, or whose
//! refusal is another rule's (D-MIXED-TYPES, a vector beside a scalar, a
//! bitwise operator's integers, an optional, a tuple), are left alone, and
//! so are two pairs the survey put to Ben: a `v2`, `vel2` or `Dir` with a
//! `Dir` under `+` or `-`, a `v2` sum with a unit `v2` (rulings ▸
//! Fifty-third round 1, question 407 (a); ty.rs ▸ arith types it), and an
//! equality of two values of another kind (a frame with a frame; round 2,
//! question 408 (a)), since `==` and `!=` are judged here only through
//! their ordering siblings.

use ldh_diag::Code;
use ldh_syntax::ast::Node;

use crate::check::Checker;
use crate::ty::{Arith, Ty};

/// Whether `t` is a number to the tables' rows.
fn number(t: &Ty) -> bool {
    matches!(
        t.numeric(),
        Ty::Int(_) | Ty::IntLit(_) | Ty::FixedLit | Ty::Fx | Ty::Px
    )
}

fn vector(t: &Ty) -> bool {
    matches!(t, Ty::V2 | Ty::Vel2)
}

fn dir(t: &Ty) -> bool {
    matches!(t, Ty::Enum(e) if e == "Dir")
}

/// Whether `t` is a type the rule judges: known, and not one whose misuse
/// another rule reports (an optional, a tuple, no value).
fn judged(t: &Ty) -> bool {
    !matches!(t, Ty::Unknown | Ty::Unit | Ty::Optional(_) | Ty::Tuple)
}

/// Whether `a op b` has no row in 04 §6, nor a refusal of another rule;
/// `ordering` tells `< <= > >=` from `==` and `!=` under
/// [`Arith::Compare`]. Bitwise operators are not asked: their operands
/// are refused as no integers (binary.rs ▸ integer_operands).
pub(crate) fn unlisted(op: Arith, ordering: bool, a: &Ty, b: &Ty) -> bool {
    if !judged(a) || !judged(b) || (op == Arith::Compare && !ordering) {
        return false;
    }
    if number(a) && number(b) {
        return false;
    }
    let plain = matches!(op, Arith::Add | Arith::Sub | Arith::Mul | Arith::Div);
    match (vector(a), vector(b), dir(a), dir(b)) {
        // Two vectors: `+ -` componentwise (with `+| -|` and the wraps,
        // 04 Revision 88), `* /` refused by the vector rule; nothing else.
        (true, true, ..) => !(plain || op == Arith::Saturating),
        // A vector beside a scalar is the vector rule's under every
        // operator (`pos + n`, `pos % 2`, `pos < n`).
        (true, false, ..) if number(b) => false,
        (false, true, ..) if number(a) => false,
        // A `Dir` with a vector or a `Dir`: `* /` refused as two vectors;
        // `+ -` a unit `v2`'s sum (question 407 (a)).
        (true, _, _, true) | (_, true, true, _) | (_, _, true, true) => {
            !(plain || op == Arith::Saturating)
        }
        // `d * s`, `s * d` and `d / s` scale a unit `v2`.
        (_, _, true, false) if number(b) => !matches!(op, Arith::Mul | Arith::Div),
        (_, _, false, true) if number(a) => op != Arith::Mul,
        _ => true,
    }
}

impl<'a> Checker<'a, '_> {
    /// Reports D-TYPE-MISMATCH where `a op b` has no row ([`unlisted`]),
    /// at the first operand that is no number (the left where neither
    /// is); `operands` are the operands' nodes and types, `op` the
    /// operator as written. True when reported.
    #[inline(never)]
    pub(crate) fn no_row(
        &mut self,
        op: Arith,
        ordering: bool,
        op_text: &str,
        operands: [(Option<Node<'a>>, &Ty); 2],
    ) -> bool {
        let [(ln, a), (rn, b)] = operands;
        if !unlisted(op, ordering, a, b) {
            return false;
        }
        let (wrong, got) = if number(a) { (rn, b) } else { (ln, a) };
        let Some(n) = wrong else {
            return false;
        };
        let shown = |t: &Ty| t.clone().defaulted().numeric().to_string();
        let (at, bt) = (shown(a), shown(b));
        let remedy = if ordering && a == b {
            format!("{at} takes == and != only")
        } else if [a, b].iter().any(|t| vector(t) || dir(t)) && !(dir(a) || dir(b)) {
            format!(
                "{op_text} takes no {at} with {bt}: a vector takes + and - with a vector, \
                 * and / with a number"
            )
        } else {
            format!("{op_text} takes no {at} with {bt}: write a number on both sides")
        };
        let place = format!("operand of {op_text}");
        let got = shown(got);
        let (start, end) = n.range();
        let d = self
            .diagnostic(
                Code::TypeMismatch,
                start,
                end,
                &[
                    ("want", "a number"),
                    ("place", &place),
                    ("got", &got),
                    ("expr", n.text().trim()),
                ],
            )
            .with_remedy(remedy);
        self.out.diags.push(d);
        true
    }
}
