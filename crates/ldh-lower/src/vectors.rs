//! Vector arithmetic as leaves (04 §6's vector rows; patterns.md Errata
//! 42): `a + b` and `a - b` of two vectors a leaf at a time, and a `Dir`'s
//! unit vector times a scalar (`dir * px`, ldh-interp dir_vec.rs: up
//! (0, −1), down (0, 1), left (−1, 0), right (1, 0)) by a branch on the
//! direction, since a unit component times `s` is `s`, `−s` or 0 exactly.
//! Any other vector-scalar product is refused by name.

use ldh_ir::ast::{self, BinaryOp, Conversion, ExprKind, Operands, Origin};
use ldh_ir::lir::{Arith, Compare, Cond, Op, Operand, Term};
use ldh_tables::{BinOp, Scalar};

use crate::LowerError;
use crate::code::Lower;

/// `Dir`'s members' tags, the built-in's order.
const UP: i64 = 0;
const DOWN: i64 = 1;
const LEFT: i64 = 2;

impl Lower<'_> {
    /// The leaves of a vector `Binary` `e`, or None when it is none.
    pub(crate) fn vector_parts(
        &mut self,
        e: &ast::Expr,
    ) -> Option<Result<Vec<Operand>, LowerError>> {
        let ExprKind::Binary {
            op: BinaryOp::Arith(op),
            operands,
            lhs,
            rhs,
        } = &e.kind
        else {
            return None;
        };
        let o = &e.origin;
        Some(match (op, operands) {
            (BinOp::Add | BinOp::Sub, Operands::Vector(_)) => {
                self.vector_sum(*op == BinOp::Add, lhs, rhs, o)
            }
            (BinOp::Mul, Operands::VectorScalar(_, s)) => match &lhs.kind {
                ExprKind::Convert {
                    conversion: Conversion::DirUnit,
                    value,
                } => self.dir_times(value, rhs, *s, o),
                _ => Err(self.unsupported("a vector times a scalar other than a `Dir`'s", o)),
            },
            _ => Err(self.unsupported("this vector operator", o)),
        })
    }

    /// `lhs ± rhs`, a leaf at a time; a side computed into fresh
    /// temporaries takes the sum in place (`a + b` is `b + a`).
    fn vector_sum(
        &mut self,
        add: bool,
        lhs: &ast::Expr,
        rhs: &ast::Expr,
        o: &Origin,
    ) -> Result<Vec<Operand>, LowerError> {
        let mark = self.next_temp;
        let a = self.parts(lhs)?;
        let b = self.parts(rhs)?;
        let fresh = |v: &[Operand]| {
            v.iter()
                .all(|p| matches!(p, Operand::Tmp { index, .. } if *index >= mark))
        };
        let op = if add { Arith::Add } else { Arith::Sub };
        let mut out = Vec::new();
        for (x, y) in a.iter().zip(&b) {
            let dst = if fresh(&a) {
                x.clone()
            } else if add && fresh(&b) {
                y.clone()
            } else {
                self.temp(&ast::Type::Scalar(x.ty()), o)?
            };
            // Addition commutes, so a fresh right side takes it in place.
            let (p, q) = if add && dst == *y { (y, x) } else { (x, y) };
            self.op(
                o,
                Op::Bin {
                    op,
                    dst: dst.clone(),
                    a: p.clone(),
                    b: q.clone(),
                },
            );
            out.push(dst);
        }
        Ok(out)
    }

    /// `dir * s`: `s` into the `x` leaf, then each leaf by the direction.
    fn dir_times(
        &mut self,
        dir: &ast::Expr,
        s: &ast::Expr,
        ty: Scalar,
        o: &Origin,
    ) -> Result<Vec<Operand>, LowerError> {
        let d = self.expr(dir)?;
        let tx = self.temp(&ast::Type::Scalar(ty), o)?;
        self.expr_into(s, tx.clone())?;
        let ty_ = self.temp(&ast::Type::Scalar(ty), o)?;
        let zero = Operand::Imm { value: 0, ty };
        let is = |n: i64| Cond::Compare {
            op: Compare::Eq,
            a: d.clone(),
            b: Operand::Imm {
                value: n,
                ty: Scalar::U8,
            },
        };
        let (up, not_up, down, not_down, left, right, join) = (
            self.new_block(o),
            self.new_block(o),
            self.new_block(o),
            self.new_block(o),
            self.new_block(o),
            self.new_block(o),
            self.new_block(o),
        );
        self.finish(
            o,
            Term::If {
                cond: is(UP),
                then: up,
                otherwise: not_up,
            },
        );
        self.enter(not_up);
        self.finish(
            o,
            Term::If {
                cond: is(DOWN),
                then: down,
                otherwise: not_down,
            },
        );
        self.enter(not_down);
        self.finish(
            o,
            Term::If {
                cond: is(LEFT),
                then: left,
                otherwise: right,
            },
        );
        let neg = |l: &mut Self, dst: &Operand, src: &Operand| {
            l.op(
                o,
                Op::Bin {
                    op: Arith::Sub,
                    dst: dst.clone(),
                    a: zero.clone(),
                    b: src.clone(),
                },
            );
        };
        let copy = |l: &mut Self, dst: &Operand, src: &Operand| {
            l.op(
                o,
                Op::Copy {
                    dst: dst.clone(),
                    src: src.clone(),
                },
            );
        };
        // up: (0, −s)
        self.enter(up);
        neg(self, &ty_, &tx);
        copy(self, &tx, &zero);
        self.finish(o, Term::Goto(join));
        // down: (0, s)
        self.enter(down);
        copy(self, &ty_, &tx);
        copy(self, &tx, &zero);
        self.finish(o, Term::Goto(join));
        // left: (−s, 0)
        self.enter(left);
        neg(self, &ty_, &tx);
        copy(self, &tx, &ty_);
        copy(self, &ty_, &zero);
        self.finish(o, Term::Goto(join));
        // right: (s, 0)
        self.enter(right);
        copy(self, &ty_, &zero);
        self.finish(o, Term::Goto(join));
        self.enter(join);
        Ok(vec![tx, ty_])
    }
}
