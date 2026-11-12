//! Operations on constants that are refused at compile time (rulings ▸
//! Fiftieth round 8 and 9, question 343): a division or a remainder by a
//! constant zero (D-DIVIDE-BY-ZERO: the interpreter would stop there and
//! the ROM's routine give all ones, and it is never meant); a constant
//! shift count at or past the left operand's width (D-LITERAL-RANGE: a
//! shift is strict, so such a count leaves no bits, or only the sign); and
//! a left shift of two literals whose exact value is past 64 bits
//! (D-LITERAL-RANGE, as other literal arithmetic is). Each in an operator
//! and in its compound assignment (`x /= 0`, `x <<= 9`).

use ldh_diag::Code;
use ldh_syntax::ast::{AssignStmt, BinExpr, BinOp, Expr, Node};

use crate::check::Checker;
use crate::literal_scan::{Lit, literal};
use crate::ty::{IntTy, Ty, shift};

/// Whether `e`, typed `t`, is a constant zero: an integer constant that
/// folds to 0, or the literal `0.0`.
fn is_zero(e: Expr<'_>, t: &Ty) -> bool {
    match t.numeric() {
        Ty::IntLit(v) => *v == 0,
        Ty::FixedLit => matches!(literal(e, false), Some(Lit::Fixed(0, _))),
        _ => false,
    }
}

impl<'a> Checker<'a, '_> {
    /// D-DIVIDE-BY-ZERO at `at`, a division or remainder whose divisor `e`
    /// (typed `t`) is a constant zero.
    #[inline(never)]
    pub(crate) fn divides_by_zero(&mut self, at: Node<'a>, e: Option<Expr<'a>>, t: &Ty) {
        if e.is_some_and(|e| is_zero(e, t)) {
            self.report_at(Code::DivideByZero, at, &[("expr", at.text().trim())]);
        }
    }

    /// The type of shift `b`, `l << r` (`left`) or `l >> r`, after its
    /// constant checks.
    #[inline(never)]
    pub(crate) fn checked_shift(&mut self, b: BinExpr<'a>, left: bool, l: &Ty, r: &Ty) -> Ty {
        let t = shift(left, l, r);
        if let (Ty::IntLit(x), Ty::IntLit(n)) = (l.numeric(), r.numeric())
            && left
            && *x != 0
            && *n >= 0
            && t == Ty::Unknown
        {
            self.literal_overflow(Expr::Binary(b));
        } else if let (Some(count), Ty::Int(it)) = (b.rhs(), l.numeric()) {
            self.shift_count(*it, left, count, r, b.0);
        }
        t
    }

    /// D-LITERAL-RANGE where `count`, typed `t`, is a constant at or past
    /// the width of `it` (or negative), in shift `at`.
    pub(crate) fn shift_count(
        &mut self,
        it: IntTy,
        left: bool,
        count: Expr<'a>,
        t: &Ty,
        at: Node<'a>,
    ) {
        let Ty::IntLit(n) = t.numeric() else { return };
        let width = i64::from(it.bits);
        if (0..width).contains(n) {
            return;
        }
        let ty = format!("a shift count of {it}");
        let max = (width - 1).to_string();
        let value = count.syntax().text().trim();
        let left_over = if it.signed && !left {
            format!("only the sign of an {it}")
        } else {
            format!("no bits of a {it}")
        };
        let d = self
            .diagnostic(
                Code::LiteralRange,
                count.syntax().range().0,
                count.syntax().range().1,
                &[
                    ("value", value),
                    ("ty", &ty),
                    ("max", &max),
                    ("place", at.text().trim()),
                ],
            )
            .with_remedy(format!(
                "use a count from 0 to {max}: a shift by {width} or more leaves {left_over}"
            ));
        self.out.diags.push(d);
    }

    /// The constant checks of compound assignment `a`, `place op= value`,
    /// its place typed `target` and its value `v`.
    #[inline(never)]
    pub(crate) fn compound_constant(&mut self, a: AssignStmt<'a>, op: BinOp, target: &Ty, v: &Ty) {
        let Some(value) = a.value() else { return };
        match op {
            BinOp::Div | BinOp::Rem => self.divides_by_zero(a.0, Some(value), v),
            BinOp::Shl | BinOp::Shr => {
                if let Ty::Int(it) = target.numeric() {
                    self.shift_count(*it, op == BinOp::Shl, value, v, a.0);
                }
            }
            _ => {}
        }
    }
}
