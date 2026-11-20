//! `min` and `max` of two or more values (04 ▸ 6 ▸ Built-ins), as the
//! interpreter runs them (ldh-interp builtins.rs): from the first value,
//! each next one taken in turn when it is lower (`min`) or higher (`max`)
//! than what is kept so far, so a tie keeps the earlier value.

use ldh_ir::ast::{self, Builtin, Origin};
use ldh_ir::lir::{Compare, Cond, Op, Operand, Term};

use crate::LowerError;
use crate::code::Lower;

impl Lower<'_> {
    /// `dst = min(args…)` or `max(args…)`, `args` two or more. Each step
    /// but the last keeps its result in a temporary, so `dst` is written
    /// once, after every argument is read (`m = max(a, b, m)`).
    pub(crate) fn min_max_into(
        &mut self,
        b: Builtin,
        args: &[&ast::Expr],
        dst: Operand,
        o: &Origin,
    ) -> Result<(), LowerError> {
        let Some((first, rest)) = args.split_first() else {
            return Err(LowerError::Internal("a `min` or `max` of nothing".into()));
        };
        let mut kept = self.expr(first)?;
        for (i, arg) in rest.iter().enumerate() {
            let next = self.expr(arg)?;
            let into = if i + 1 == rest.len() {
                dst.clone()
            } else {
                self.temp_of(dst.ty(), o)?
            };
            self.pick(b, kept, next, into.clone(), o);
            kept = into;
        }
        Ok(())
    }

    /// `into = y` when `y` beats `x` (`min`: `y < x`; `max`: `x < y`),
    /// else `into = x`.
    fn pick(&mut self, b: Builtin, x: Operand, y: Operand, into: Operand, o: &Origin) {
        let (a, c) = if b == Builtin::Min {
            (y.clone(), x.clone())
        } else {
            (x.clone(), y.clone())
        };
        let (take_y, take_x, join) = (self.new_block(o), self.new_block(o), self.new_block(o));
        self.finish(
            o,
            Term::If {
                cond: Cond::Compare {
                    op: Compare::Lt,
                    a,
                    b: c,
                },
                then: take_y,
                otherwise: take_x,
            },
        );
        for (blk, src) in [(take_y, y), (take_x, x)] {
            self.enter(blk);
            self.op(
                o,
                Op::Copy {
                    dst: into.clone(),
                    src,
                },
            );
            self.finish(o, Term::Goto(join));
        }
        self.enter(join);
    }
}
