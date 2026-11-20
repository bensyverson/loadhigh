//! `await fade in|out n` (04 §7; patterns.md Errata 111). The interpreter
//! steps the fade in its trail, a tick at a time (ldh-interp waits.rs ▸
//! fade_step): nothing in the tick of the `await`, then after its i-th
//! tick the screen shifted ⌊3i ÷ n⌋ out or 3 − ⌊3i ÷ n⌋ in, ending in its
//! n-th; `fade 0` at its end level at once. With n a constant, each step
//! where the shift changes (and the first, which sets it whatever an
//! earlier fade left) is an [`Op::Shade`] after a `wait` of the ticks
//! since the last, so a `suspend` that freezes the trail freezes the fade
//! and a `race` that ends drops it, as the interpreter's frame does.

use ldh_ir::ast::{self, FadeDirection, Origin};
use ldh_ir::lir::{Op, Term};

use crate::LowerError;
use crate::code::Lower;
use crate::fold::fold;

/// The shift of a fade of `n` after its `i`-th tick (0 < n).
fn shift(direction: FadeDirection, i: u32, n: u32) -> u8 {
    let level = (3 * i / n).min(3) as u8;
    match direction {
        FadeDirection::Out => level,
        FadeDirection::In => 3 - level,
    }
}

impl Lower<'_> {
    pub(crate) fn await_fade(
        &mut self,
        o: &Origin,
        direction: FadeDirection,
        frames: &ast::Expr,
    ) -> Result<(), LowerError> {
        let Some(n) = fold(self.m.p, frames)
            .filter(|v| v.ty().frac() == 0)
            .map(|v| v.raw())
            .filter(|&n| (0..=0xFFFF).contains(&n))
        else {
            return Err(self.unsupported("an `await fade` of a computed or wide count", o));
        };
        let n = n as u32;
        if n == 0 {
            let end = match direction {
                FadeDirection::Out => 3,
                FadeDirection::In => 0,
            };
            self.op(o, Op::Shade(end));
            return Ok(());
        }
        let mut at = 0;
        let mut shown = None;
        for i in 1..=n {
            let s = shift(direction, i, n);
            if shown != Some(s) {
                self.fade_wait(o, i - at);
                at = i;
                self.op(o, Op::Shade(s));
                shown = Some(s);
            }
        }
        if at < n {
            self.fade_wait(o, n - at);
        }
        Ok(())
    }

    /// `wait k` (T6), k at least 1, the code after it in a new block.
    fn fade_wait(&mut self, o: &Origin, k: u32) {
        let resume = self.new_block(o);
        self.wait_ns.push(k);
        self.finish(
            o,
            Term::WaitTicks {
                n: k as u16,
                resume,
            },
        );
        self.waited(false);
        self.enter(resume);
    }
}
