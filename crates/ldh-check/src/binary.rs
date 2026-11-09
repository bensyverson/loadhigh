//! Binary expressions: the common type of `l op r` (03 ▸ Arithmetic) and
//! D-MIXED-WIDTH.

use ldh_diag::Code;
use ldh_syntax::ast::{BinExpr, BinOp, Expr};

use crate::check::Checker;
use crate::ty::{Arith, ArithError, Ty, arith, shift};

impl<'a> Checker<'a, '_> {
    /// Types a binary expression. A left-nested chain (`a + b + c`, as
    /// deep as the parser allows) is typed bottom-up in a loop rather than
    /// by recursion, so its depth costs no stack.
    pub fn binary(&mut self, b: BinExpr<'a>) -> Ty {
        let mut spine = vec![b];
        while let Some(Expr::Binary(inner)) = spine.last().and_then(|s| s.lhs()) {
            spine.push(inner);
        }
        let innermost = *spine.last().expect("one level");
        let mut l = innermost.lhs().map_or(Ty::Unknown, |e| self.expr(e));
        for (i, level) in spine.iter().enumerate().rev() {
            l = self.binary_level(*level, l);
            if i > 0 {
                let key = self.key(level.0);
                self.out.expr_types.insert(key, l.clone());
            }
        }
        l
    }

    /// One level of a binary chain, its left side typed `l`.
    fn binary_level(&mut self, b: BinExpr<'a>, l: Ty) -> Ty {
        // `K.alive && …`: the right side runs only where the left holds.
        let guards = self.guarded.len();
        if let (Some(BinOp::And), Some(lhs)) = (b.op(), b.lhs()) {
            self.collect_guards(lhs);
        }
        let r = b.rhs().map_or(Ty::Unknown, |e| self.expr(e));
        self.guarded.truncate(guards);
        let Some(op) = b.op() else {
            return Ty::Unknown;
        };
        let arith_op = match op {
            BinOp::Add => Arith::Add,
            BinOp::Sub => Arith::Sub,
            BinOp::Mul => Arith::Mul,
            BinOp::Div => Arith::Div,
            BinOp::Rem => Arith::Rem,
            BinOp::BitAnd => Arith::BitAnd,
            BinOp::BitOr => Arith::BitOr,
            BinOp::BitXor => Arith::BitXor,
            BinOp::SatAdd | BinOp::SatSub => Arith::Saturating,
            BinOp::Shl | BinOp::Shr => return shift(op == BinOp::Shl, &l, &r),
            BinOp::Range | BinOp::RangeIncl => return Ty::Unknown,
            _ => {
                // Comparisons and logic; mixing widths is checked in the
                // common type all the same.
                if op.is_comparison() {
                    self.mixed(b, &l, &r, Arith::Add);
                }
                return Ty::Bool;
            }
        };
        self.mixed(b, &l, &r, arith_op)
    }

    /// The common type of `l op r`, reporting D-MIXED-WIDTH.
    fn mixed(&mut self, b: BinExpr<'a>, l: &Ty, r: &Ty, op: Arith) -> Ty {
        match arith(op, l, r) {
            Ok(t) => t,
            Err(ArithError::MixedWidth { int, fixed }) => {
                let (lhs, rhs) = (b.lhs(), b.rhs());
                let text = |e: Option<Expr<'a>>| e.map_or("", |e| e.syntax().text());
                let int_first = matches!(l, Ty::Int(_));
                let (a, bb) = if int_first {
                    (text(lhs), text(rhs))
                } else {
                    (text(rhs), text(lhs))
                };
                let fixed_name = fixed.to_string();
                let range = if fixed == Ty::Fx {
                    "±127.996"
                } else {
                    "±32,767.996"
                };
                let op_text = b.op_token().map_or("", |t| t.text(b.0.source));
                self.report_at(
                    Code::MixedWidth,
                    b.0,
                    &[
                        ("a_ty", &int.to_string()),
                        ("a", a),
                        ("b_ty", &fixed_name),
                        ("b", bb),
                        ("range", range),
                        ("op", op_text),
                    ],
                );
                Ty::Unknown
            }
        }
    }
}
