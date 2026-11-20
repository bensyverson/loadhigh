//! `await fade in|out n` (04 §7; patterns.md Errata 111 and 149). The
//! interpreter steps the fade in its trail, a tick at a time (ldh-interp
//! waits.rs ▸ fade_step): nothing in the tick of the `await`, then in its
//! i-th tick after it the screen is set to the shift ⌊3i ÷ n⌋ out or
//! 3 − ⌊3i ÷ n⌋ in, ending in its n-th; `fade 0` at its end level at once.
//! The shift is written in every step, so a second fade running beside
//! this one is overwritten in each tick this one steps after it (review
//! rv163 F1). With n a constant, the steps fall in at most four runs of one
//! shift; each step is an [`Op::Shade`] after a `wait 1`, a short run
//! unrolled and a longer one a loop on a counter kept where its owner keeps
//! a waiting `repeat`'s (repeats.rs), so a `suspend` that freezes the
//! trail freezes the fade and a `race` that ends drops it, as the
//! interpreter's frame does.

use ldh_ir::ast::{self, FadeDirection, Origin};
use ldh_ir::lir::{Arith, Compare, Cond, Op, Operand, Term};
use ldh_tables::Scalar;

use crate::LowerError;
use crate::code::{Lower, Turn};
use crate::fold::fold;

/// The longest run of one shift written out step by step; a longer one
/// loops. A step costs about 20 bytes and a loop about 40 (`ldh budget`
/// on a 60-tick fade, review rv163 F1), so a run of 3 or more loops.
const UNROLLED: u32 = 2;

/// The shift of a fade of `n` after its `i`-th tick (0 < n).
fn shift(direction: FadeDirection, i: u32, n: u32) -> u8 {
    let level = (3 * i / n).min(3) as u8;
    match direction {
        FadeDirection::Out => level,
        FadeDirection::In => 3 - level,
    }
}

/// A fade's tick count, when it is a constant the ROM takes.
fn count(p: &ast::Program, frames: &ast::Expr) -> Option<u32> {
    fold(p, frames)
        .filter(|v| v.ty().frac() == 0)
        .map(|v| v.raw())
        .filter(|&n| (0..=0xFFFF).contains(&n))
        .map(|n| n as u32)
}

/// The steps of a fade of `n` (0 < n) as runs: (shift, steps).
fn runs(direction: FadeDirection, n: u32) -> Vec<(u8, u32)> {
    let mut out: Vec<(u8, u32)> = Vec::new();
    for i in 1..=n {
        let s = shift(direction, i, n);
        match out.last_mut() {
            Some((last, k)) if *last == s => *k += 1,
            _ => out.push((s, 1)),
        }
    }
    out
}

/// The type of the counter `await w` loops on, when it is a fade with a
/// run past [`UNROLLED`]; None for any other wait.
pub(crate) fn counter(p: &ast::Program, w: &ast::Wait) -> Option<Scalar> {
    let ast::Wait::Fade { direction, frames } = w else {
        return None;
    };
    let longest = runs(*direction, count(p, frames)?)
        .into_iter()
        .map(|(_, k)| k)
        .max()?;
    if longest <= UNROLLED {
        None
    } else if longest <= 0xFF {
        Some(Scalar::U8)
    } else {
        Some(Scalar::U16)
    }
}

impl Lower<'_> {
    pub(crate) fn await_fade(
        &mut self,
        o: &Origin,
        direction: FadeDirection,
        frames: &ast::Expr,
    ) -> Result<(), LowerError> {
        let Some(n) = count(self.m.p, frames) else {
            return Err(self.unsupported("an `await fade` of a computed or wide count", o));
        };
        if n == 0 {
            let end = match direction {
                FadeDirection::Out => 3,
                FadeDirection::In => 0,
            };
            self.op(o, Op::Shade(end));
            return Ok(());
        }
        for (s, k) in runs(direction, n) {
            if k <= UNROLLED {
                for _ in 0..k {
                    self.fade_step(o, s);
                }
            } else {
                self.fade_loop(o, s, k)?;
            }
        }
        Ok(())
    }

    /// `wait 1`, then the screen shifted `s`.
    fn fade_step(&mut self, o: &Origin, s: u8) {
        let resume = self.new_block(o);
        self.wait_ns.push(1);
        self.finish(o, Term::WaitTicks { n: 1, resume });
        self.waited(false);
        self.enter(resume);
        self.op(o, Op::Shade(s));
    }

    /// `k` steps of shift `s`, as `repeat k` lowers a body that waits
    /// (repeats.rs): the counter is set, and each pass while it is above 0
    /// takes one off and steps.
    fn fade_loop(&mut self, o: &Origin, s: u8, k: u32) -> Result<(), LowerError> {
        let counter = self.repeat_counter(o)?;
        let ty = counter.ty();
        self.op(
            o,
            Op::Copy {
                dst: counter.clone(),
                src: Operand::Imm {
                    value: i64::from(k),
                    ty,
                },
            },
        );
        // The head is reached again past the step's wait, so no local
        // before the loop is live in it, and it runs at the trail's own
        // turn too.
        self.kill_locals();
        self.turn = self.turn.join(Turn::OWN);
        let head_turn = self.turn;
        let head = self.new_block(o);
        self.finish(o, Term::Goto(head));
        let body = self.new_block(o);
        let exit = self.new_block(o);
        self.enter(head);
        self.finish(
            o,
            Term::If {
                cond: Cond::Compare {
                    op: Compare::Ne,
                    a: counter.clone(),
                    b: Operand::Imm { value: 0, ty },
                },
                then: body,
                otherwise: exit,
            },
        );
        self.enter(body);
        self.op(
            o,
            Op::Bin {
                op: Arith::Sub,
                dst: counter.clone(),
                a: counter,
                b: Operand::Imm { value: 1, ty },
            },
        );
        self.fade_step(o, s);
        self.finish(o, Term::Goto(head));
        self.turn = head_turn;
        self.enter(exit);
        Ok(())
    }
}
