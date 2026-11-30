//! `for i in a..b` and `for i in a..=b` (04 ▸ 3; ldh-interp exec.rs ▸
//! range_step; patterns.md Errata 132): both bounds are read once, at
//! entry, `a` first, in their one type, which is the binder's; the body
//! runs while the binder is below the end (at or below the last value for
//! `..=`). The binder is the counter, since the body cannot write it (a
//! `for` binder is a `let`): a temporary in a script, a frame local in a
//! proc, fn or task. An exclusive range steps by one at its foot and tests
//! at its head, the step never passing the type's maximum since the
//! binder is below the end; an inclusive one tests `a <= b` once, then
//! leaves at its foot when the binder is the last value, before the step,
//! so `250..=255` in a `u8` ends without wrapping.
//!
//! The end, unless it folds to a constant, is held in a temporary, which
//! no wait keeps (patterns.md §1); and a script's binder is a temporary
//! too. So where the body can wait, both live where the trail keeps state
//! across waits (patterns.md Errata 159): a task's frame (the binder its
//! local, the end a hidden cell), or the owner's record (trail_frames.rs,
//! repeats.rs ▸ Counters). A body that leaves on every pass over bounds
//! that fold to a pass never reaches what follows the statement, as 08's
//! Revisions 1201 and 1202 rule (code.rs ▸ reached).

use ldh_check::Waits;
use ldh_ir::ast::{self, Origin, StmtKind};
use ldh_ir::lir::{Arith, Compare, Cond, Op, Operand, Term};

use crate::LowerError;
use crate::code::{Lower, Turn};
use crate::code_flow::LoopExits;
use crate::reach::visit_reach;

impl Lower<'_> {
    /// Where the range `for` at `o` whose body can wait keeps its
    /// computed end: its task frame's cell, or its owner's (repeats.rs ▸
    /// Counters).
    fn range_end(&self, o: &Origin) -> Result<Operand, LowerError> {
        let missing = || self.unsupported("this `for` over a range (its end's cell)", o);
        if let Some(f) = self.tasks.last() {
            let &(address, ty) = f.repeats.ends.get(o).ok_or_else(missing)?;
            return Ok(Operand::Abs { address, ty });
        }
        if self.routine.is_some() {
            return Err(missing());
        }
        let &(offset, ty) = self
            .statics
            .repeats(self.owner)
            .ends
            .get(o)
            .ok_or_else(missing)?;
        Ok(if self.item.is_some() {
            Operand::Saved { offset, ty }
        } else {
            Operand::Base { offset, ty }
        })
    }

    /// The refusal of a `for` over a range whose start is `from`, named
    /// by its type.
    fn range_refusal(&self, from: &ast::Expr, o: &Origin) -> LowerError {
        let what = format!("a `for` over a range of {}", crate::naming::shape(&from.ty));
        self.unsupported(&what, o)
    }

    pub(crate) fn range_for(
        &mut self,
        o: &Origin,
        binder: &ast::Binder,
        (from, to): (&ast::Expr, &ast::Expr),
        inclusive: bool,
        body: &ast::Block,
    ) -> Result<(), LowerError> {
        // A loop that only copies a constant's elements is no loop
        // (block_copies.rs).
        if self.block_copy(o, binder, (from, to), inclusive, body)? {
            return Ok(());
        }
        let ty = crate::expr::scalar(&from.ty)
            .filter(|t| !t.fixed() && *t != ldh_tables::Scalar::Bool)
            .ok_or_else(|| self.range_refusal(from, o))?;
        let waits = crate::waits::body_waits(self.m.p, body) != Some(Waits::Never);
        let end_const =
            crate::fold::fold(self.m.p, to).map(|v| Operand::Imm { value: v.raw(), ty });
        // A body that waits: the binder and a computed end live where the
        // trail keeps state across waits, its task frame or its owner's
        // record (Errata 159).
        let stored_end = match (&end_const, waits) {
            (None, true) => Some(self.range_end(o)?),
            _ => None,
        };
        let stored = !self.framed() && waits;
        let i = if self.framed() {
            match self.frame_local(binder.slot, o)?.as_slice() {
                [one] => one.clone(),
                _ => return Err(self.range_refusal(from, o)),
            }
        } else if stored {
            match self.trail_local(binder).as_deref() {
                Some([one]) => one.clone(),
                _ => return Err(self.range_refusal(from, o)),
            }
        } else {
            self.temp_of(ty, o)?
        };
        // Both bounds are read in order before either is stored, through
        // a temporary each where the binder is a stored cell.
        let start = if stored {
            self.temp_of(ty, o)?
        } else {
            i.clone()
        };
        self.expr_into(from, start.clone())?;
        let end = match (end_const, stored_end) {
            (Some(c), _) => c,
            (None, Some(cell)) => {
                let t = self.temp_of(ty, o)?;
                self.expr_into(to, t.clone())?;
                self.op(
                    o,
                    Op::Copy {
                        dst: cell.clone(),
                        src: t,
                    },
                );
                cell
            }
            (None, None) => {
                let t = self.temp_of(ty, o)?;
                self.expr_into(to, t.clone())?;
                t
            }
        };
        if start != i {
            self.op(
                o,
                Op::Copy {
                    dst: i.clone(),
                    src: start,
                },
            );
        }
        if stored {
            self.bind_trail_local(binder.slot.0, &from.ty, vec![i.clone()]);
        } else if !self.framed() {
            self.locals.insert(binder.slot.0, i.clone());
        }
        // As `while`'s (code_flow.rs): a body that waits reaches its head
        // again past the wait, at the trail's own turn too.
        if waits {
            self.kill_locals();
            let mut until = false;
            visit_reach(self.m, body, &mut |s| {
                until |= matches!(s.kind, StmtKind::Wait(ast::WaitFor::Until(_)));
            });
            self.turn = self.turn.join(Turn {
                nested: false,
                own: true,
                unstored: until,
            });
        }
        let head_turn = self.turn;
        let test = |op, a: &Operand, b: &Operand| Cond::Compare {
            op,
            a: a.clone(),
            b: b.clone(),
        };
        let b = self.new_block(o);
        let step = self.new_block(o);
        let exit = self.new_block(o);
        // Exclusive: the head tests, the foot steps then goes to the head.
        // Inclusive: one test at entry, then the foot leaves at the last
        // value or steps and goes straight to the body.
        let head = if inclusive {
            self.finish(
                o,
                Term::If {
                    cond: test(Compare::Le, &i, &end),
                    then: b,
                    otherwise: exit,
                },
            );
            None
        } else {
            let head = self.new_block(o);
            self.finish(o, Term::Goto(head));
            self.enter(head);
            self.finish(
                o,
                Term::If {
                    cond: test(Compare::Lt, &i, &end),
                    then: b,
                    otherwise: exit,
                },
            );
            Some(head)
        };
        self.loops.push(LoopExits::Plain {
            head: step,
            exit,
            jumped: false,
        });
        self.enter(b);
        let lowered = self.block(body);
        let jumped = matches!(
            self.loops.pop(),
            Some(LoopExits::Plain { jumped: true, .. })
        );
        lowered?;
        let falls = self.reached();
        if falls {
            self.finish(o, Term::Goto(step));
        }
        self.enter(step);
        let again = match head {
            Some(head) => head,
            None => {
                let inc = self.new_block(o);
                self.finish(
                    o,
                    Term::If {
                        cond: test(Compare::Eq, &i, &end),
                        then: exit,
                        otherwise: inc,
                    },
                );
                self.enter(inc);
                b
            }
        };
        self.op(
            o,
            Op::Bin {
                op: Arith::Add,
                dst: i.clone(),
                a: i,
                b: Operand::Imm { value: 1, ty },
            },
        );
        self.finish(o, Term::Goto(again));
        if waits {
            self.turn = head_turn;
        }
        self.locals.remove(&binder.slot.0);
        // The same rule as `repeat`'s (repeats.rs ▸ repeat_stmt; 08
        // Revisions 1201 and 1202): a range whose bounds fold to a pass
        // and whose every pass leaves never reaches its exit — the body
        // falls out for no step to test the bound again, and no `break` or
        // `continue` jumps anywhere.
        let pass = match (
            crate::fold::fold(self.m.p, from),
            crate::fold::fold(self.m.p, to),
        ) {
            (Some(a), Some(b)) if inclusive => a.raw() <= b.raw(),
            (Some(a), Some(b)) => a.raw() < b.raw(),
            _ => false,
        };
        if !falls && !jumped && pass {
            self.no_fall_through();
        } else {
            self.enter(exit);
        }
        Ok(())
    }
}
