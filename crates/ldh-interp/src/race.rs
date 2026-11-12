//! `race` and `par` (04 ▸ 3: branches in textual order; 04 ▸ 4) and
//! `finally`, which runs when its statement completes or is aborted, the
//! innermost first (04 ▸ 3 ▸ Lifecycle, 04 ▸ 4).

use ldh_syntax::ast::Block;

use crate::error::{Fault, R};
use crate::exec::{Exec, Flow, Outcome};
use crate::trail::{Branch, Env, Frame, Wait};

/// What a turn of a `race` or `par` frame came to.
pub enum RaceTurn<'a> {
    /// Some branch still waits: the frame, to keep.
    Waiting(Frame<'a>),
    /// It ended: its own `finally` body, to run next in the trail. The
    /// losing branches' inner `finally` bodies have run.
    Ended(Option<Block<'a>>),
    /// A branch left it by `break`, `continue` or `return`: the race is
    /// aborted, its `finally` has run, and the flow goes on outward.
    Exit(Flow<'a>),
    /// A branch stopped its trail (`goto`, its owner's `kill`).
    Stopped,
}

/// Lets each frozen branch's `wait N` stand still (04 ▸ 5), nested races
/// included.
pub fn freeze_waits(frames: &mut [Frame<'_>], wait: &mut Option<Wait<'_>>, ticks: u32) {
    match wait {
        Some(Wait::Tick { until, since }) if *since != ticks => {
            *until = until.saturating_add(1);
        }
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

/// What aborting statements came to.
#[derive(Clone, Copy, Default)]
pub struct Aborted {
    /// How many `suspend others` bodies it left, for the caller to release
    /// or not.
    pub left: u32,
    /// Whether a `finally` it ran stopped the trail (a `kill` or `goto`
    /// reached through a proc, or an `emit` whose handler killed the slot):
    /// the stop wins over any `break`, `continue` or `return` the abort was
    /// for (04 ▸ 3, "A slot killed this tick stops running for the rest of
    /// the tick"; question 352).
    pub stopped: bool,
}

impl Aborted {
    fn add(&mut self, other: Aborted) {
        self.left += other.left;
        self.stopped |= other.stopped;
    }
}

impl<'a> Exec<'_, 'a> {
    /// Runs `body`, a `finally` block, to its end, weighed for the frames a
    /// `finally` run inside another stacks (depth.rs); whether it stopped
    /// the trail. A stop ends the body there, as at any statement.
    pub fn run_finally(&mut self, body: Block<'a>, env: &mut Env<'a>, base: usize) -> R<bool> {
        self.deeper(crate::depth::FINALLY_WEIGHT, "finally")?;
        let saved = self.label.take();
        let mut frames = vec![Frame::block(body, env.slots.len())];
        let out = self.run(&mut frames, env, base);
        self.label = saved;
        self.shallower(crate::depth::FINALLY_WEIGHT);
        Ok(matches!(out?, Outcome::Stopped))
    }

    /// Aborts the statements `frames` are inside: pops them all, running
    /// each `finally` innermost first with the locals in scope where it is
    /// written, a losing branch's own locals included (04 ▸ 3, "in reverse
    /// nesting order"). Every `finally` runs once, even after one of them
    /// stopped the trail, as at any stop.
    pub fn abort(
        &mut self,
        frames: &mut Vec<Frame<'a>>,
        env: &mut Env<'a>,
        base: usize,
    ) -> R<Aborted> {
        let mut out = Aborted::default();
        while let Some(f) = frames.pop() {
            match f {
                Frame::Block { env_len, .. }
                | Frame::For { env_len, .. }
                | Frame::Range { env_len, .. } => {
                    env.slots.truncate(env_len);
                }
                Frame::Suspend => out.left += 1,
                Frame::Race {
                    branches,
                    finally,
                    prefix,
                    ..
                } => {
                    out.add(self.abort_branches(branches, prefix, env, base)?);
                    if let Some(body) = finally {
                        out.stopped |= self.run_finally(body, env, base)?;
                    }
                }
                _ => {}
            }
        }
        Ok(out)
    }

    /// Aborts each branch not done, its locals swapped in above `prefix`;
    /// weighed for the frames an abort of races nested in branches stacks
    /// (depth.rs).
    fn abort_branches(
        &mut self,
        branches: Vec<Branch<'a>>,
        prefix: usize,
        env: &mut Env<'a>,
        base: usize,
    ) -> R<Aborted> {
        self.deeper(crate::depth::ABORT_WEIGHT, "race")?;
        let mut total = Aborted::default();
        let mut out = Ok(());
        for mut b in branches.into_iter().filter(|b| !b.done) {
            env.slots.truncate(prefix);
            env.slots.append(&mut b.locals);
            match self.abort(&mut b.frames, env, base) {
                Ok(a) => total.add(a),
                Err(e) => {
                    out = Err(e);
                    break;
                }
            }
        }
        env.slots.truncate(prefix);
        self.shallower(crate::depth::ABORT_WEIGHT);
        out.map(|()| total)
    }

    /// Leaves `n` `suspend others` bodies of this trail (04 ▸ 5).
    pub fn release(&mut self, n: u32) {
        if let Some(label) = self.label {
            self.world.release((self.owner, label), n);
        }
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
                Some(self.run_branch(b, env, base))
            } else {
                None
            };
            b.locals = env.slots.split_off(*prefix);
            match out.transpose()? {
                None => {}
                // A branch frozen at a `suspend others` freezes the trail
                // from there: no later branch runs this turn.
                Some(Outcome::Waiting(Wait::Issue)) => {
                    b.wait = Some(Wait::Issue);
                    break;
                }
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
        let Some(end) = end else {
            return Ok(RaceTurn::Waiting(f));
        };
        let Frame::Race {
            branches,
            finally,
            prefix,
            ..
        } = f
        else {
            unreachable!("still the race frame")
        };
        // The losers are aborted; a suspension they hold ends here, unless
        // the trail stopped, whose suspension ends in phase 5 (04 ▸ 5). A
        // loser's `finally` or the race's own that stops the trail turns
        // the race's end, or the exit, into that stop (rv28 F1).
        let aborted = self.abort_branches(branches, prefix, env, base)?;
        let exit = match end {
            Outcome::Done if !aborted.stopped => {
                self.release(aborted.left);
                return Ok(RaceTurn::Ended(finally));
            }
            _ if aborted.stopped => None,
            Outcome::Done | Outcome::Stopped => None,
            Outcome::Break => Some(Flow::Break),
            Outcome::Continue => Some(Flow::Continue),
            Outcome::Returned(v) => Some(Flow::Return(v)),
            Outcome::Waiting(_) => unreachable!("a waiting branch does not end the race"),
        };
        if exit.is_some() {
            self.release(aborted.left);
        }
        let stopped = match finally {
            Some(body) => self.run_finally(body, env, base)?,
            None => false,
        };
        Ok(match exit {
            Some(flow) if !stopped => RaceTurn::Exit(flow),
            _ => RaceTurn::Stopped,
        })
    }

    /// Runs a branch, weighed for the frames a race nested in a branch
    /// stacks (depth.rs).
    fn run_branch(&mut self, b: &mut Branch<'a>, env: &mut Env<'a>, base: usize) -> R<Outcome<'a>> {
        self.deeper(crate::depth::RACE_WEIGHT, "race")?;
        let out = self.run(&mut b.frames, env, base);
        self.shallower(crate::depth::RACE_WEIGHT);
        out
    }

    fn branch_due(&mut self, b: &mut Branch<'a>, env: &mut Env<'a>, base: usize) -> R<bool> {
        let w = &self.world;
        Ok(match b.wait {
            None | Some(Wait::Branches) => true,
            Some(Wait::Tick { until, .. }) => w.ticks >= until,
            Some(Wait::Press { button, since }) => w.pressed(button) && w.ticks > since,
            Some(Wait::Release { button, since }) => w.released(button) && w.ticks > since,
            // The race frame is off the trail while its turn runs, so a
            // stop here could not abort it.
            Some(Wait::Until(c)) => self
                .eval(c, env, base)
                .map_err(Fault::outside_trail)?
                .truth(c.syntax().text())?,
            Some(Wait::Issue) => w.suspension.is_none(),
        })
    }
}
