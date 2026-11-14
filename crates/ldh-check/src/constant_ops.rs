//! Operations on constants that are refused at compile time (rulings ▸
//! Fiftieth round 8 and 9, question 343): a division or a remainder by a
//! constant zero (D-DIVIDE-BY-ZERO: the interpreter would stop there and
//! the ROM's routine give all ones, and it is never meant); a constant
//! shift count at or past the left operand's width, `fx` 16 and `px` 24
//! raw bits among them, or negative (D-LITERAL-RANGE: a shift is strict,
//! so such a count leaves no bits, or only the sign); and a left shift of
//! two literals whose exact value is past 64 bits (D-LITERAL-RANGE, as
//! other literal arithmetic is). Each in an operator and in its compound
//! assignment (`x /= 0`, `x <<= 9`). A constant is a literal, literals the
//! checker folds, or a top-level `let` it folds (const_values.rs). A count
//! that is no constant is any unsigned integer (04 §6 ▸ Shifts): one of a
//! signed type is D-TYPE-MISMATCH, as a wait's is (wait_counts.rs).

use ldh_syntax::ast::{BinExpr, Expr, Node};

use crate::check::Checker;
use crate::ty::{Ty, shift};

impl<'a> Checker<'a, '_> {
    /// The type of shift `b`, `l << r` (`left`) or `l >> r`, after its
    /// constant checks; Unknown where a literal is shifted by a count that
    /// is no constant (literal_shift.rs).
    #[inline(never)]
    pub(crate) fn checked_shift(&mut self, b: BinExpr<'a>, left: bool, l: &Ty, r: &Ty) -> Ty {
        if self.optional_operand(b, l, r) {
            return Ty::Unknown;
        }
        if self.shift_operands_refused((b.lhs(), l), (b.rhs(), r)) {
            return Ty::Unknown;
        }
        let refused = self.literal_shifted(b, l, r);
        // A literal shifted by a count the checker folds is literals alone,
        // and so is an untyped top-level `let` of literals (question 380).
        let (folded_l, folded_r);
        let l = match (l.numeric(), b.lhs()) {
            (Ty::Unknown, Some(e)) if !refused => match self.const_value(e) {
                Some(v) => {
                    folded_l = Ty::IntLit(v);
                    &folded_l
                }
                None => l,
            },
            _ => l,
        };
        let r = match (l.numeric(), r.numeric(), b.rhs()) {
            (Ty::IntLit(_), Ty::Int(_), Some(count)) => match self.const_value(count) {
                Some(n) => {
                    folded_r = Ty::IntLit(n);
                    &folded_r
                }
                None => r,
            },
            _ => r,
        };

        if refused {
            Ty::Unknown
        } else {
            shift(left, l, r)
        }
    }

    /// D-TYPE-MISMATCH at the first operand of a shift spelled `op` that
    /// is a known type of no row (04 §6: a shift keeps its left operand's
    /// type, a number, shifting a fixed-point value's raw bits, and its
    /// count is an unsigned integer; review rv37 F7: `n << f` and `n << b`
    /// checked clean, and `n = b << 1` was typed `bool`). A fixed-point count's remedy rounds (question
    /// 213). Whether one was reported.
    fn shift_operands_refused(
        &mut self,
        (lhs, l): (Option<Expr<'a>>, &Ty),
        (rhs, r): (Option<Expr<'a>>, &Ty),
    ) -> bool {
        self.shift_operand_nodes_refused((lhs.map(|e| e.syntax()), l), (rhs, r))
    }

    /// [`Self::shift_operands_refused`] with the left operand a node, a
    /// compound assignment's place.
    #[inline(never)]
    fn shift_operand_nodes_refused(
        &mut self,
        (_, l): (Option<Node<'a>>, &Ty),
        (rhs, r): (Option<Expr<'a>>, &Ty),
    ) -> bool {
        // A fixed-point value shifts its raw bits (04 §6); a fixed-point
        // literal is literal_shifted's.
        let shifts = |t: &Ty| {
            crate::binary::takes_bits(t)
                || matches!(
                    t,
                    Ty::Fx | Ty::Px | Ty::FixedLit | Ty::Optional(_) | Ty::Unit
                )
        };
        if !shifts(l.numeric()) {
            return true;
        }
        let (r, Some(_)) = (r.numeric(), rhs) else {
            return false;
        };
        !(crate::binary::takes_bits(r) || matches!(r, Ty::Optional(_) | Ty::Unit))
    }
}

/// `text` as one line for a remedy, rebuilt from its tokens: comments
/// dropped, and each run of whitespace, line breaks and comments between
/// two tokens one space.
pub(crate) fn one_line(text: &str) -> String {
    let (tokens, _) = ldh_syntax::lex(text);
    let mut out = String::new();
    let mut gap = false;
    for t in tokens {
        if t.kind.is_trivia() {
            gap = true;
            continue;
        }
        if gap && !out.is_empty() {
            out.push(' ');
        }
        gap = false;
        out.push_str(&text[t.start..t.end()]);
    }
    out
}
