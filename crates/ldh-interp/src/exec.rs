//! Statement execution: a trail's frames run until it waits, ends or is
//! stopped (04 ▸ 3, 04 ▸ 4).

use crate::error::{DebugCheck, Fault, Limit, R, Unsupported};
use crate::memory::{OwnerId, World};
use crate::model::{Model, OwnerDef};
use crate::race::RaceTurn;
use crate::trail::{Env, ForOver, Frame, Opted, TrailLabel, Wait};
use crate::value::Val;

/// The context a trail runs in: the program, the state, and whose trail.
pub struct Exec<'w, 'a> {
    pub model: &'w Model<'a>,
    pub world: &'w mut World<'a>,
    pub owner: OwnerId,
    /// The trail the code runs for, for `at`, the freeze and `suspend`
    /// (a `fn` or `proc` body, and a `finally` body, runs as its trail's);
    /// None outside a trail (a default, a guard, phase 5's abort of a
    /// killed actor's or an old scene's trails).
    pub label: Option<TrailLabel>,
    pub running: Running,
    /// Whether the running code is inside an `allow tear { }` block: fresh
    /// for a trail's turn, carried into a called body or a handler an
    /// `emit` runs (trail.rs ▸ Opted).
    pub tear: Opted,
}

/// Whose statements are running.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Running {
    /// A trail's own, each recorded as the trail's resume point.
    Trail,
    /// A `fn` or `proc` body, or a `finally` body (a proc body, 04 ▸ 3 ▸
    /// Lifecycle), which never waits, so has no resume point.
    Body,
}

/// How a run of a trail's frames ended.
pub enum Outcome<'a> {
    Waiting(Wait<'a>),
    /// Its statements ran out.
    Done,
    /// `return` in a `fn` or `proc` body.
    Returned(Val),
    /// `goto`, the owner's own `kill`, or a statement during which its slot
    /// was killed: the trail stops at once (04 ▸ 3).
    Stopped,
    /// `break` or `continue` with no loop in these frames: a race branch's,
    /// for the loop around the race.
    Break,
    Continue,
}

/// What one statement asks of the run loop.
pub(crate) enum Flow<'a> {
    Next,
    /// The frame on top has ended.
    Pop,
    Push(Frame<'a>),
    /// Two frames, the second on top.
    Push2(Frame<'a>, Frame<'a>),
    Wait(Wait<'a>),
    Stop,
    Return(Val),
    Break,
    Continue,
}

/// One step of the `for i in a..b` on top of `frames`: binds the next value
/// and runs the body, or ends the loop.
fn range_step<'a>(frames: &mut Vec<Frame<'a>>, env: &mut Env) -> Flow<'a> {
    let Some(Frame::Range {
        binder,
        next,
        end,
        ty,
        body,
        env_len,
    }) = frames.last_mut()
    else {
        unreachable!("the top frame is a range")
    };
    env.slots.truncate(*env_len);
    if *next >= *end {
        frames.pop();
        return Flow::Next;
    }
    let v = Val::Num(ldh_tables::Value::new(*next, *ty));
    *next += 1;
    env.push(*binder, v);
    Flow::Push(Frame::block(body, env.slots.len()))
}

/// One step of the `repeat` on top of `frames`.
fn repeat_step<'a>(frames: &mut Vec<Frame<'a>>, env: &Env) -> Flow<'a> {
    let Some(Frame::Repeat { left, body }) = frames.last_mut() else {
        unreachable!("the top frame is a repeat")
    };
    if *left > 0 {
        *left -= 1;
        Flow::Push(Frame::block(body, env.slots.len()))
    } else {
        frames.pop();
        Flow::Next
    }
}

/// The default of the steps (statements, loop heads and block ends) one
/// tick may run (`RunOptions::step_budget`, `--step-budget`; rulings ▸
/// Seventy-third round 9), all
/// trails and `emit` entries together: a runaway guard only, so that an
/// `emit` cycle or a loop the checker should have refused stops with
/// `Limit::StepBudget` instead of running for minutes (review rv22 M12).
/// It is not a bound on a legal tick: a tick may run long, and the ROM then
/// lags, showing the previous frame (04 ▸ 3), so a bounded loop of any
/// length is legal (rv25 F7; open question 324). 4,194,304 steps is some
/// 1.4 million statements at about three steps a statement in a loop, which
/// at 10 cycles a statement, the fastest the ROM runs one, is about 200
/// DMG frames (70,224 cycles each), over 3 s of lag in one tick; a debug
/// build reaches it in about 4 to 7 s. The heaviest tick of the 19 frozen
/// order-case traces runs 46 steps (measured 2026-11-11 by a temporary
/// maximum kept in `Interp::tick`, over `cargo test -p ldh-interp --test it
/// -- traces::`). (This said a tick needs at most a frame's worth of
/// steps, which is wrong: a tick is not bounded by a frame.)
pub const STEPS_PER_TICK: u32 = 1 << 22;

impl<'w, 'a> Exec<'w, 'a> {
    /// The limit a tick stops with past its step budget, naming the loop
    /// that has gone round most since the trail last waited (the runaway:
    /// the statement the last step happened to be in would be an inner
    /// loop's, or any other, by chance), else the statement the trail is
    /// at; out of line, off `run`'s frame.
    #[inline(never)]
    fn over_budget(&self, frames: &[Frame<'a>]) -> Fault {
        let current = |f: &Frame<'a>| match f {
            Frame::Block { stmts, next, .. } => stmts.get(next.saturating_sub(1)),
            _ => None,
        };
        // The outermost on a tie: its rounds hold the inner loops'.
        let runaway = frames
            .iter()
            .enumerate()
            .filter_map(|(i, f)| match f {
                Frame::While { count, .. } if *count > 1 && i > 0 => Some((i, *count)),
                _ => None,
            })
            .max_by_key(|&(i, count)| (count, std::cmp::Reverse(i)))
            .and_then(|(i, _)| current(&frames[i - 1]));
        let at = runaway.or_else(|| frames.iter().rev().find_map(current));
        Fault::limit(Limit::StepBudget, at.map_or("", |s| self.text(&s.origin)))
    }

    pub fn owner_def(&self, id: OwnerId) -> &'w OwnerDef<'a> {
        match id {
            OwnerId::Scene => &self.model.scenes[self.world.scene_index],
            OwnerId::Actor { group, .. } => &self.model.kinds[self.model.groups[group].kind],
        }
    }

    /// Runs `frames` until the trail waits or ends. `base` is where the
    /// running callable's locals start. `run` is on every recursion through
    /// statements, so its frame holds only the loop: each step and each
    /// ending is a helper's (depth.rs).
    pub fn run(
        &mut self,
        frames: &mut Vec<Frame<'a>>,
        env: &mut Env,
        base: usize,
    ) -> R<Outcome<'a>> {
        let opted = self.tear.enter();
        // The member these frames run as, which a recycling spawn may
        // replace mid-statement (replaced.rs).
        let me = crate::replaced::incarnation(self.world, self.owner);
        loop {
            self.world.steps += 1;
            if self.world.steps > self.world.step_budget {
                self.tear.restore(opted);
                return Err(self.over_budget(frames));
            }
            if frames.is_empty() {
                self.tear.restore(opted);
                return Ok(Outcome::Done);
            }
            self.note_tear(frames);
            // A slot killed during a step, by whatever code the step ran (a
            // call, a spawn's defaults, an `emit`'s handlers), stops its
            // trail at the step's end; one killed before it goes on (04 ▸
            // 3; questions 320 and 366, review rv27 F1).
            let was_killed = self.killed();
            // A call in the statement's expression stopped this trail
            // (question 352): it stops here, as a `goto` would.
            let flow = match self.step(frames, env, base) {
                Ok(_) if !was_killed && self.killed() => Flow::Stop,
                Ok(flow) => flow,
                Err(Fault::Stopped(_)) => Flow::Stop,
                Err(e) => {
                    self.tear.restore(opted);
                    return Err(e);
                }
            };
            // A slot a recycling spawn took during the step from the member
            // these frames run as stops them there, the old member back in
            // the slot for their `finally` bodies (question 430 (a)).
            let flow = if self.replaced(me) { Flow::Stop } else { flow };
            let applied = self.apply(flow, frames, env, base);
            if !matches!(applied, Ok(None)) {
                self.tear.restore(opted);
                return applied.map(|out| out.expect("tested above"));
            }
        }
    }

    /// Whether the code about to run is inside an `allow tear { }` body:
    /// `frames`, or the code that started their run (trail.rs ▸ Opted).
    #[inline(never)]
    pub(crate) fn note_tear(&mut self, frames: &[Frame<'a>]) {
        self.tear.note(Frame::tear_allowed(frames));
    }

    /// Whether the running code's owner was killed this tick; out of line,
    /// off `run`'s frame.
    #[inline(never)]
    fn killed(&self) -> bool {
        self.world.killed(self.owner)
    }

    /// Whether the running code's member of generation `me` was replaced
    /// by a recycling spawn, and is now swapped back into its slot to stop
    /// (replaced.rs); out of line, off `run`'s frame.
    #[inline(never)]
    fn replaced(&mut self, me: u32) -> bool {
        !self.world.replaced.is_empty()
            && crate::replaced::incarnation(self.world, self.owner) != me
            && crate::replaced::swap_in(self.world, self.owner, me)
    }

    /// One step of the frame on top of `frames`.
    fn step(&mut self, frames: &mut Vec<Frame<'a>>, env: &mut Env, base: usize) -> R<Flow<'a>> {
        match frames.last_mut() {
            Some(Frame::Block { .. }) => self.block_step(frames, env, base),
            Some(Frame::While { .. }) => self.while_step(frames, env, base),
            Some(Frame::Repeat { .. }) => Ok(repeat_step(frames, env)),
            Some(Frame::For { .. }) => self.for_step(frames, env),
            Some(Frame::Range { .. }) => Ok(range_step(frames, env)),
            Some(Frame::Race { .. }) => self.race_step(frames, env, base),
            Some(&mut Frame::Suspend { which }) => {
                // The suspension's level ends at the statement (04 ▸ 5).
                frames.pop();
                self.release(which);
                Ok(Flow::Next)
            }
            Some(Frame::Cut { .. }) => self.try_cut(frames),
            Some(Frame::AllowTear) => {
                frames.pop();
                Ok(Flow::Next)
            }
            Some(Frame::Issue { .. }) => self.try_issue(frames, env),
            Some(Frame::Builtin(_)) => self.builtin_step(frames, env, base),
            None => unreachable!("run steps only a trail with frames"),
        }
    }

    /// The next statement of the block on top of `frames`, or the block's
    /// end.
    fn block_step(
        &mut self,
        frames: &mut Vec<Frame<'a>>,
        env: &mut Env,
        base: usize,
    ) -> R<Flow<'a>> {
        let Some(Frame::Block {
            stmts,
            next,
            env_len,
        }) = frames.last_mut()
        else {
            unreachable!("the top frame is a block")
        };
        if *next == stmts.len() {
            env.slots.truncate(*env_len);
            frames.pop();
            return Ok(Flow::Next);
        }
        let st = &stmts[*next];
        *next += 1;
        self.world.cur = Some(st);
        if let (Some(label), Running::Trail) = (self.label, self.running)
            && let Some(o) = self.world.owner_mut(self.owner)
        {
            o.at.insert(label, st);
        }
        self.stmt(st, env, base)
    }

    fn while_step(
        &mut self,
        frames: &mut Vec<Frame<'a>>,
        env: &mut Env,
        base: usize,
    ) -> R<Flow<'a>> {
        let Some(Frame::While { cond, body, .. }) = frames.last() else {
            unreachable!("the top frame is a while")
        };
        let (cond, body) = (*cond, *body);
        if !self
            .value(cond, env, base)?
            .truth(self.text(&cond.origin))?
        {
            frames.pop();
            return Ok(Flow::Next);
        }
        let Some(Frame::While { max, count, .. }) = frames.last_mut() else {
            unreachable!("the top frame is this while")
        };
        *count += 1;
        if let Some(m) = max
            && *count > *m
        {
            return Err(DebugCheck::LoopBound { max: *m }.into());
        }
        Ok(Flow::Push(Frame::block(body, env.slots.len())))
    }

    fn for_step(&mut self, frames: &mut [Frame<'a>], env: &mut Env) -> R<Flow<'a>> {
        let Some(Frame::For {
            binder,
            items,
            over,
            next,
            body,
            env_len,
        }) = frames.last_mut()
        else {
            unreachable!("the top frame is a for")
        };
        env.slots.truncate(*env_len);
        // A pool's slot killed this tick is skipped when the loop reaches
        // it (04 ▸ 3, kill during iteration); an array's elements are all
        // visited.
        while matches!(*over, ForOver::Pool | ForOver::PoolSlots(..))
            && let Some(Val::Actor(Some(r))) = items.get(*next)
            && self.world.resolve(*r)?.is_none_or(|a| a.killed)
        {
            *next += 1;
        }
        if *next < items.len() {
            if let ForOver::Table(Some((row, s))) | ForOver::Array(Some((row, s))) = *over {
                env.push(row, Val::Num(ldh_tables::Value::new(*next as i64, s)));
            }
            if let (ForOver::PoolSlots(slot, s), Val::Actor(Some(r))) = (*over, &items[*next]) {
                env.push(slot, Val::Num(ldh_tables::Value::new(r.slot as i64, s)));
            }
            env.push(*binder, items[*next].clone());
            *next += 1;
            Ok(Flow::Push(Frame::block(body, env.slots.len())))
        } else {
            Ok(Flow::Pop)
        }
    }

    fn race_step(
        &mut self,
        frames: &mut Vec<Frame<'a>>,
        env: &mut Env,
        base: usize,
    ) -> R<Flow<'a>> {
        let f = frames.pop().expect("the top frame");
        Ok(match self.race_turn(f, env, base)? {
            RaceTurn::Waiting(f) => {
                frames.push(f);
                Flow::Wait(Wait::Branches)
            }
            RaceTurn::Ended => Flow::Next,
            RaceTurn::Exit(flow) => flow,
            RaceTurn::Stopped => Flow::Stop,
        })
    }

    /// Does what a step's flow asks; the outcome, if the run ends here.
    fn apply(
        &mut self,
        flow: Flow<'a>,
        frames: &mut Vec<Frame<'a>>,
        env: &mut Env,
        base: usize,
    ) -> R<Option<Outcome<'a>>> {
        match flow {
            Flow::Next => {}
            Flow::Pop => {
                frames.pop();
            }
            Flow::Push(f) => frames.push(f),
            Flow::Push2(f, g) => {
                frames.push(f);
                frames.push(g);
            }
            Flow::Wait(w) => {
                // A script's `max N` counts iterations since the last wait
                // (04 ▸ 4).
                for f in frames.iter_mut() {
                    if let Frame::While { count, .. } = f {
                        *count = 0;
                    }
                }
                return Ok(Some(Outcome::Waiting(w)));
            }
            Flow::Stop => {
                // An aborted statement's `finally` runs (04 ▸ 4); the
                // suspension, if this trail holds one, ends in phase 5 (04
                // ▸ 5).
                self.abort(frames, env, base)?;
                return Ok(Some(Outcome::Stopped));
            }
            Flow::Return(v) => {
                // A `finally` the return runs may stop the trail (rv28 F1).
                let aborted = self.abort(frames, env, base)?;
                if aborted.stopped {
                    return Ok(Some(Outcome::Stopped));
                }
                self.commit_left(aborted.left);
                return Ok(Some(Outcome::Returned(v)));
            }
            Flow::Break => {
                if !self.unwind_to_loop(frames, env) {
                    return Ok(Some(Outcome::Break));
                }
                frames.pop();
            }
            Flow::Continue => {
                if !self.unwind_to_loop(frames, env) {
                    return Ok(Some(Outcome::Continue));
                }
            }
        }
        Ok(None)
    }

    /// Pops frames down to the innermost loop, leaving any `suspend` body
    /// on the way; whether there was a loop.
    fn unwind_to_loop(&mut self, frames: &mut Vec<Frame<'a>>, env: &mut Env) -> bool {
        while let Some(f) = frames.last() {
            match *f {
                ref f if f.is_loop() => break,
                Frame::Block { env_len, .. } => env.slots.truncate(env_len),
                Frame::Suspend { which } => self.release(which),
                _ => {}
            }
            frames.pop();
        }
        !frames.is_empty()
    }

    /// The `suspend` on top of `frames`, reached or waiting: it issues and
    /// its body runs, or the trail waits for the suspension in force to end
    /// (04 ▸ 5).
    fn try_issue(&mut self, frames: &mut Vec<Frame<'a>>, env: &Env) -> R<Flow<'a>> {
        let Some(&Frame::Issue { body, which }) = frames.last() else {
            unreachable!("the top frame is a suspend")
        };
        // control.rs ▸ suspend_stmt refuses one outside a trail, naming it.
        let label = self
            .label
            .ok_or_else(|| Unsupported::new("`suspend` outside a trail", ""))?;
        if !self.world.issue((self.owner, label), which) {
            // A callable's body never waits (04 ▸ 4): its `suspend others`
            // that must wait to issue is a debug check (question 350 (b)).
            if self.running == Running::Body {
                return Err(DebugCheck::ProcSuspendWaits.into());
            }
            return Ok(Flow::Wait(Wait::Issue));
        }
        frames.pop();
        // The body runs above the marker that ends it.
        Ok(Flow::Push2(
            Frame::Suspend { which },
            Frame::block(body, env.slots.len()),
        ))
    }
}
