//! Vector arithmetic as leaves (04 §6's vector rows; patterns.md Errata
//! 42): `a + b` and `a - b` of two vectors a leaf at a time, and a `Dir`'s
//! unit vector times a scalar (`dir * px`, ldh-interp dir_vec.rs: up
//! (0, −1), down (0, 1), left (−1, 0), right (1, 0)) by a branch on the
//! direction, since a unit component times `s` is `s`, `−s` or 0 exactly;
//! any other vector times or divided by a scalar a component at a time
//! (patterns.md Errata 155).

use ldh_ir::ast::{self, BinaryOp, Conversion, ExprKind, Operands, Origin, Vector};
use ldh_ir::lir::{Arith, Compare, Cond, Op, Operand, Term};
use ldh_tables::{BinOp, SatOp, Scalar};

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
        let o = &e.origin;
        match &e.kind {
            // `aim` and `rotated` (angles.rs).
            ExprKind::Call(c) if crate::angles::is_vector_call(c) => {
                return Some(self.angle_vector_parts(c, o));
            }
            // `-v`: each component negated by its scalar's row (04 §6).
            ExprKind::Unary {
                op: ast::UnaryOp::Neg,
                operand,
            } => return Some(self.vector_neg(operand, o)),
            // A `vel2` where a `v2` is wanted: each `fx` widened to `px`.
            ExprKind::Convert {
                conversion: Conversion::Vel2ToV2,
                value,
            } => return Some(self.vel2_to_v2(value, o)),
            // A `Dir` beside a vector: its unit `v2`.
            ExprKind::Convert {
                conversion: Conversion::DirUnit,
                value,
            } => {
                let one = Operand::Imm {
                    value: 1 << Scalar::Px.frac(),
                    ty: Scalar::Px,
                };
                return Some(self.dir_scaled(value, one, Scalar::Px, o));
            }
            _ => {}
        }
        let ExprKind::Binary {
            op,
            operands,
            lhs,
            rhs,
        } = &e.kind
        else {
            return None;
        };
        let sum = sum_op(*op);
        Some(match (op, operands) {
            (_, Operands::Vector(_)) if sum.is_some() => {
                self.vector_sum(sum.unwrap_or(Arith::Add), lhs, rhs, o)
            }
            (
                BinaryOp::Arith(BinOp::Mul) | BinaryOp::Wrap(ast::WrapOp::Mul),
                Operands::VectorScalar(vt, s),
            ) => match &lhs.kind {
                ExprKind::Convert {
                    conversion: Conversion::DirUnit,
                    value,
                } => self.dir_times(value, rhs, *s, o),
                // `16 * d` keeps its written order (ldh-interp arith.rs).
                _ if is_vector(&lhs.ty) => self.vector_scale(Arith::Mul, lhs, rhs, *vt, o),
                _ => self.vector_scale(Arith::Mul, rhs, lhs, *vt, o),
            },
            (BinaryOp::Arith(BinOp::Div), Operands::VectorScalar(vt, _)) => {
                self.vector_scale(Arith::Div, lhs, rhs, *vt, o)
            }
            _ => {
                let what = format!("the vector operator `{}`", op.symbol());
                Err(self.unsupported(&what, o))
            }
        })
    }

    /// `x = x op e` for a vector place `x` and a sum `op` (`x op= e`, 04
    /// §6 ▸ Compound assignment), in place a component at a time, as the
    /// scalar `x.c op= e.c` is: no temporaries for the result, and none
    /// for `e`'s leaves unless one may share a byte with a component of
    /// `x` written before it is read (alias.rs). Whether it applied.
    pub(crate) fn vector_in_place(
        &mut self,
        o: &Origin,
        dst: &[Operand],
        value: &ast::Expr,
    ) -> Result<bool, LowerError> {
        let ExprKind::Binary {
            op,
            operands: Operands::Vector(_),
            lhs,
            rhs,
        } = &value.kind
        else {
            return Ok(false);
        };
        let Some(op) = sum_op(*op) else {
            return Ok(false);
        };
        // Only a place addressed directly: ldh-gb's carry chain through a
        // pointer (`Ind`, `Other`) costs more in place than the sum into
        // fresh temporaries and one copy (std.grid's `mover.pos += d_px`
        // cost Sokoban's run600 147 M-cycles in place).
        let direct = |p: &Operand| {
            matches!(
                p,
                Operand::Base { .. } | Operand::Saved { .. } | Operand::Abs { .. }
            )
        };
        if !dst.iter().all(direct) || !is_place(lhs) || self.parts(lhs)? != dst {
            return Ok(false);
        }
        let mut b = self.parts(rhs)?;
        if b.len() != dst.len() {
            return Err(LowerError::Internal(format!(
                "a vector sum of {} leaves into {}",
                b.len(),
                dst.len()
            )));
        }
        let read_late =
            crate::alias::reads_written(dst, &b, is_place(rhs), self.statics.union_start);
        for i in 0..b.len() {
            if read_late[i] {
                let t = self.temp_of(b[i].ty(), o)?;
                self.op(
                    o,
                    Op::Copy {
                        dst: t.clone(),
                        src: b[i].clone(),
                    },
                );
                b[i] = t;
            }
        }
        for (d, y) in dst.iter().zip(b) {
            self.op(
                o,
                Op::Bin {
                    op,
                    dst: d.clone(),
                    a: d.clone(),
                    b: y,
                },
            );
        }
        Ok(true)
    }

    /// `-v`, a component at a time: `0 - c`.
    fn vector_neg(&mut self, v: &ast::Expr, o: &Origin) -> Result<Vec<Operand>, LowerError> {
        let mark = self.next_temp;
        let parts = self.parts(v)?;
        let mut out = Vec::new();
        for p in parts {
            let ty = p.ty();
            let dst = match p {
                Operand::Tmp { index, .. } if index >= mark => p.clone(),
                _ => self.temp(&ast::Type::Scalar(ty), o)?,
            };
            self.op(
                o,
                Op::Bin {
                    op: Arith::Sub,
                    dst: dst.clone(),
                    a: Operand::Imm { value: 0, ty },
                    b: p,
                },
            );
            out.push(dst);
        }
        Ok(out)
    }

    /// A `vel2`'s components widened into a `v2`'s, each `fx` cast into a
    /// fresh `px` temporary (exact: 04 §6's `fx` into `px`).
    fn vel2_to_v2(&mut self, v: &ast::Expr, o: &Origin) -> Result<Vec<Operand>, LowerError> {
        let parts = self.parts(v)?;
        let mut out = Vec::new();
        for p in parts {
            let dst = self.temp_of(Scalar::Px, o)?;
            self.op(
                o,
                Op::Cast {
                    dst: dst.clone(),
                    src: p,
                },
            );
            out.push(dst);
        }
        Ok(out)
    }

    /// `lhs ± rhs`, a leaf at a time; a side computed into fresh
    /// temporaries takes the sum in place (`a + b` is `b + a`).
    fn vector_sum(
        &mut self,
        op: Arith,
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
        let add = matches!(op, Arith::Add | Arith::SatAdd);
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

    /// `v * k` or `v / k`, each component by the scalar (04 §6's vector
    /// rows): a fixed-point `Bin` a component, math32.asm's (patterns.md
    /// Errata 155), into the component's own fresh temporary when it has
    /// one (the routine reads both operands before it writes).
    fn vector_scale(
        &mut self,
        op: Arith,
        v: &ast::Expr,
        k: &ast::Expr,
        vt: Vector,
        o: &Origin,
    ) -> Result<Vec<Operand>, LowerError> {
        let mark = self.next_temp;
        let parts = self.parts(v)?;
        let k = self.expr(k)?;
        let ty = match vt {
            Vector::V2 => Scalar::Px,
            Vector::Vel2 => Scalar::Fx,
        };
        let mut out = Vec::new();
        for p in parts {
            let fresh = matches!(p, Operand::Tmp { index, .. } if index >= mark);
            let dst = if fresh && p.ty() == ty {
                p.clone()
            } else {
                self.temp_of(ty, o)?
            };
            self.op(
                o,
                Op::Bin {
                    op,
                    dst: dst.clone(),
                    a: p,
                    b: k.clone(),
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
        let tx = self.temp(&ast::Type::Scalar(ty), o)?;
        self.expr_into(s, tx.clone())?;
        self.dir_scaled_into(dir, tx, ty, o)
    }

    /// `dir * s` for an operand `s` (a constant, or a value already
    /// computed).
    fn dir_scaled(
        &mut self,
        dir: &ast::Expr,
        s: Operand,
        ty: Scalar,
        o: &Origin,
    ) -> Result<Vec<Operand>, LowerError> {
        let tx = self.temp(&ast::Type::Scalar(ty), o)?;
        self.op(
            o,
            Op::Copy {
                dst: tx.clone(),
                src: s,
            },
        );
        self.dir_scaled_into(dir, tx, ty, o)
    }

    /// `dir * s`, `s` already in the `x` leaf `tx`.
    fn dir_scaled_into(
        &mut self,
        dir: &ast::Expr,
        tx: Operand,
        ty: Scalar,
        o: &Origin,
    ) -> Result<Vec<Operand>, LowerError> {
        let d = self.expr(dir)?;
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

/// The ROM's row for `+ -`, `+% -%` and `+| -|` of two vectors, a
/// component at a time by the component's scalar row: `+` and `+%` are one
/// `Add` (the ROM keeps the low bits, 04 §6), `+|` its `SatAdd`.
fn sum_op(op: BinaryOp) -> Option<Arith> {
    Some(match op {
        BinaryOp::Arith(BinOp::Add) | BinaryOp::Wrap(ast::WrapOp::Add) => Arith::Add,
        BinaryOp::Arith(BinOp::Sub) | BinaryOp::Wrap(ast::WrapOp::Sub) => Arith::Sub,
        BinaryOp::Sat(SatOp::Add) => Arith::SatAdd,
        BinaryOp::Sat(SatOp::Sub) => Arith::SatSub,
        _ => return None,
    })
}

/// Whether `e` reads a place (a name or a field path), whose leaves are
/// operands the reading computes nothing into.
pub(crate) fn is_place(e: &ast::Expr) -> bool {
    match &e.kind {
        ExprKind::Name(_) => true,
        ExprKind::Field { base, .. } => is_place(base),
        _ => false,
    }
}

/// Whether `t` is a vector's type.
fn is_vector(t: &ast::Type) -> bool {
    matches!(t, ast::Type::V2 | ast::Type::Vel2)
}
