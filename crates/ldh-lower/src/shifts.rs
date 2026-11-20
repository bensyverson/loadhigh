//! A shift by a computed count (04 ▸ 6 ▸ Shifts; rulings ▸ Fiftieth round
//! 9; patterns.md Errata 131): the count is never masked, and a count at
//! or past the width gives 0 for `<<` and the sign for `>>` (ldh-tables
//! convert.rs ▸ shl, shr), so the count is held to the width first, then
//! the value shifts one bit a pass while the counter is above 0. A shift
//! by a constant is one `Shift` of that many bits (expr.rs).

use ldh_ir::ast::{self, Origin};
use ldh_ir::lir::{Arith, Compare, Cond, Op, Operand, Term};
use ldh_tables::Scalar;

use crate::LowerError;
use crate::code::Lower;

impl Lower<'_> {
    /// `dst = lhs << rhs` (`left`) or `lhs >> rhs`, `rhs` not a constant.
    /// The value is computed before the count, as the interpreter
    /// evaluates them, into a temporary unless `dst` is a fresh one, so a
    /// count that reads `dst`'s place reads it before the store.
    pub(crate) fn computed_shift(
        &mut self,
        o: &Origin,
        left: bool,
        lhs: &ast::Expr,
        rhs: &ast::Expr,
        dst: Operand,
    ) -> Result<(), LowerError> {
        let ty = dst.ty();
        // A fresh temporary, which nothing else reads (a local's may be
        // the count's own place).
        let fresh = matches!(dst, Operand::Tmp { index, ty }
            if u16::from(index) + ty.bytes() as u16 == u16::from(self.next_temp));
        let work = if fresh {
            dst.clone()
        } else {
            self.temp_of(ty, o)?
        };
        self.expr_into(lhs, work.clone())?;
        let count = self.expr(rhs)?;
        let cty = count.ty();
        if cty.signed() || cty.fixed() || cty == Scalar::Bool {
            let what = format!("a shift by a `{}` count", cty.name());
            return Err(self.unsupported(&what, o));
        }
        let width = i64::from(ty.bits());
        let counter = self.temp_of(Scalar::U8, o)?;
        let wide = self.new_block(o);
        let narrow = self.new_block(o);
        let head = self.new_block(o);
        let body = self.new_block(o);
        let done = self.new_block(o);
        // Past the width the value no longer changes, so the counter is
        // the count held to the width, in one byte.
        self.finish(
            o,
            Term::If {
                cond: Cond::Compare {
                    op: Compare::Gt,
                    a: count.clone(),
                    b: Operand::Imm {
                        value: width,
                        ty: cty,
                    },
                },
                then: wide,
                otherwise: narrow,
            },
        );
        self.enter(wide);
        self.op(
            o,
            Op::Copy {
                dst: counter.clone(),
                src: Operand::Imm {
                    value: width,
                    ty: Scalar::U8,
                },
            },
        );
        self.finish(o, Term::Goto(head));
        self.enter(narrow);
        let src = count;
        if cty == Scalar::U8 {
            self.op(
                o,
                Op::Copy {
                    dst: counter.clone(),
                    src,
                },
            );
        } else {
            self.op(
                o,
                Op::Cast {
                    dst: counter.clone(),
                    src,
                },
            );
        }
        self.finish(o, Term::Goto(head));
        self.enter(head);
        self.finish(
            o,
            Term::If {
                cond: Cond::Compare {
                    op: Compare::Ne,
                    a: counter.clone(),
                    b: Operand::Imm {
                        value: 0,
                        ty: Scalar::U8,
                    },
                },
                then: body,
                otherwise: done,
            },
        );
        self.enter(body);
        self.op(
            o,
            Op::Shift {
                dst: work.clone(),
                left,
                n: 1,
            },
        );
        self.op(
            o,
            Op::Bin {
                op: Arith::Sub,
                dst: counter.clone(),
                a: counter,
                b: Operand::Imm {
                    value: 1,
                    ty: Scalar::U8,
                },
            },
        );
        self.finish(o, Term::Goto(head));
        self.enter(done);
        if work != dst {
            self.op(o, Op::Copy { dst, src: work });
        }
        Ok(())
    }
}
