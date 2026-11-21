//! `cut [fade N] { body }` (04 §7 ▸ `cut`; patterns.md Errata 82): the
//! suspension of every other owner, issued as `suspend others` issues it;
//! with a fade, the fade out and a wait of N to the armed tick; the
//! arming, [`Term::WaitBetween`], after which the body follows in the
//! trail's own script, run by MainLoop between ticks; and a wait of N (1
//! for a bare cut) to the tick the trail resumes in. The runtime starts
//! the fade in and lifts the suspension at the start of that tick's phase
//! 3 (runtime.asm ▸ CutBetween, CutTick), and a `goto` in the body hands
//! the fade in to the new scene.

use ldh_ir::ast::{self, Origin};
use ldh_ir::lir::{Fading, Op, ScriptOwner, Term};

use crate::LowerError;
use crate::code::Lower;

impl Lower<'_> {
    pub(crate) fn cut_stmt(
        &mut self,
        o: &Origin,
        fade: u16,
        body: &ast::Block,
    ) -> Result<(), LowerError> {
        // The interpreter stops on these when the body would run (cut.rs):
        // the body runs as its trail's code, which a branch is not between
        // ticks. An awaited task's body is the trail's code, lowered
        // inline at its call site with its frame in place (tasks.rs), so
        // its cut is the trail's (leaf jfh0SY); a task awaited in a branch
        // is in `in_race`.
        if !self.in_race.is_empty() {
            return Err(self.unsupported("a `cut` in a `race` branch", o));
        }
        if self.item.is_some() {
            return Err(self.unsupported("a `cut` in a `for` body", o));
        }
        if self.statics.named_suspends {
            // A cut issues as a `suspend others` does, and would wait to
            // issue past a named suspension (named_sites.rs).
            return Err(self.unsupported("a `cut` in a program with a named `suspend`", o));
        }
        let site = *self.site_count;
        *self.site_count += 1;
        let pooled = match self.owner {
            ScriptOwner::Kind(k) => self.statics.pooled[k],
            ScriptOwner::Scene(_) => false,
        };
        self.site_pooled.push(pooled);
        self.sites.push(site);
        self.op(o, Op::SuspendSet(site));
        if fade > 0 {
            self.op(
                o,
                Op::Fade {
                    way: Fading::Out,
                    n: fade,
                },
            );
            self.wait_ticks(o, fade);
        }
        let between = self.new_block(o);
        self.finish(
            o,
            Term::WaitBetween {
                site,
                fade,
                resume: between,
            },
        );
        self.waited(false);
        self.enter(between);
        // The body is a proc body (04 §7 ▸ `cut`): its `return` leaves
        // only the body, as an inlined proc's does.
        let exit = self.new_block(o);
        self.inline_exits.push((exit, false, None));
        let out = self.block(body);
        self.inline_exits.pop();
        out?;
        if self.is_open() {
            self.finish(o, Term::Goto(exit));
        }
        self.enter(exit);
        self.wait_ticks(o, fade.max(1));
        Ok(())
    }

    /// `wait n` (T6), n a constant at least 1, with the code after it in a
    /// new block.
    fn wait_ticks(&mut self, o: &Origin, n: u16) {
        let resume = self.new_block(o);
        self.wait_ns.push(u32::from(n));
        self.finish(o, Term::WaitTicks { n, resume });
        self.waited(false);
        self.enter(resume);
    }
}
