//! `race` and `par` (04 ▸ 3: branches in textual order; 04 ▸ 4) and
//! `finally`, which runs when its statement completes or is aborted, the
//! innermost first (04 ▸ 3 ▸ Lifecycle, 04 ▸ 4).

use ldh_syntax::ast::Block;

use crate::error::R;
use crate::exec::{Exec, Outcome};
use crate::trail::{Branch, Env, Frame, Wait};
use crate::value::Val;

/// What a turn of a `race` or `par` frame came to.
pub enum RaceTurn<'a> {
    /// Some branch still waits: the frame, to keep.
    Waiting(Frame<'a>),
    /// It ended: the `finally` bodies to run now, innermost first.
    Ended(Vec<Block<'a>>),
    Stopped,
    Returned(Val<'a>),
}

/// The `finally` bodies of the statements `frames` are inside, innermost
/// first: an aborted trail runs these (04 ▸ 3, "in reverse nesting order").
pub fn finally_bodies<'a>(frames: &[Frame<'a>], out: &mut Vec<Block<'a>>) {
    for f in frames.iter().rev() {
        if let Frame::Race {
            branches, finally, ..
        } = f
        {
            for b in branches.iter().filter(|b| !b.done) {
                finally_bodies(&b.frames, out);
            }
            out.extend(finally.iter().copied());
        }
    }
}

/// Lets each frozen branch's `wait N` stand still (04 ▸ 5), nested races
/// included.
pub fn freeze_waits(frames: &mut [Frame<'_>], wait: &mut Option<Wait<'_>>, ticks: u32) {
    match wait {
        Some(Wait::Tick { until, since }) if *since != ticks => *until += 1,
        Some(Wait::Branches) => {
            if let Some(Frame::Race { branches, .. }) = frames.last_mut() {
                for b in branches.iter_mut().filter(|b| !b.done) {
                    freeze_waits(&mut b.frames, &mut b.wait, ticks);
                }
            }
        }
        _ => {}
    }
}

impl<'a> Exec<'_, 'a> {
    /// Runs `bodies` (finally blocks, innermost first) to their end.
    pub fn run_finally(&mut self, bodies: Vec<Block<'a>>, env: &mut Env<'a>, base: usize) -> R<()> {
        let saved = self.label.take();
        let mut frames: Vec<Frame<'a>> = bodies
            .into_iter()
            .rev()
            .map(|b| Frame::block(b, env.slots.len()))
            .collect();
        let out = self.run(&mut frames, env, base);
        self.label = saved;
        out.map(|_| ())
    }

    /// One turn of a `race` or `par` frame: each branch not done, in
    /// textual order, runs if it has not started or its wait is due.
    pub fn race_turn(
        &mut self,
        mut f: Frame<'a>,
        env: &mut Env<'a>,
        base: usize,
    ) -> R<RaceTurn<'a>> {
        let Frame::Race {
            branches,
            all,
            started,
            prefix,
            ..
        } = &mut f
        else {
            unreachable!("race_turn is given a race frame")
        };
        let mut end = None;
        for b in branches.iter_mut().filter(|b| !b.done) {
            env.slots.append(&mut b.locals);
            let go = !*started || self.branch_due(b, env, base)?;
            let out = if go {
                b.wait = None;
                Some(self.run(&mut b.frames, env, base))
            } else {
                None
            };
            b.locals = env.slots.split_off(*prefix);
            match out.transpose()? {
                None => {}
                Some(Outcome::Waiting(w)) => b.wait = Some(w),
                Some(Outcome::Done) => {
                    b.done = true;
                    // The first branch to complete ends a race (04 ▸ 4).
                    if !*all {
                        end = Some(Outcome::Done);
                        break;
                    }
                }
                Some(other) => {
                    b.done = true;
                    end = Some(other);
                    break;
                }
            }
        }
        *started = true;
        if end.is_none() && branches.iter().all(|b| b.done) {
            end = Some(Outcome::Done);
        }
        let mut bodies = Vec::new();
        match end {
            None => Ok(RaceTurn::Waiting(f)),
            Some(Outcome::Returned(v)) => Ok(RaceTurn::Returned(v)),
            Some(Outcome::Stopped) => {
                finally_bodies(std::slice::from_ref(&f), &mut bodies);
                self.run_finally(bodies, env, base)?;
                Ok(RaceTurn::Stopped)
            }
            Some(_) => {
                finally_bodies(std::slice::from_ref(&f), &mut bodies);
                Ok(RaceTurn::Ended(bodies))
            }
        }
    }

    fn branch_due(&mut self, b: &mut Branch<'a>, env: &mut Env<'a>, base: usize) -> R<bool> {
        let w = &self.world;
        Ok(match b.wait {
            None | Some(Wait::Branches) => true,
            Some(Wait::Tick { until, .. }) => w.ticks >= until,
            Some(Wait::Press { button, since }) => w.pressed(button) && w.ticks > since,
            Some(Wait::Release { button, since }) => w.released(button) && w.ticks > since,
            Some(Wait::Until(c)) => self.eval(c, env, base)?.truth(c.syntax().text())?,
        })
    }
}
