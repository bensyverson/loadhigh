//! Statement execution: a trail's frames run until it waits, ends or is
//! stopped (04 ▸ 3, 04 ▸ 4).

use ldh_check::{NodeKey, Resolution};
use ldh_syntax::ast::Node;

use crate::error::{DebugCheck, Fault, Limit, R, Unsupported};
use crate::memory::{OwnerId, World};
use crate::model::{Model, OwnerDef};
use crate::race::RaceTurn;
use crate::stmts::stmt_label;
use crate::trail::{Env, ForOver, Frame, TrailLabel, Wait};
use crate::value::Val;

/// The context a trail runs in: the program, the state, and whose trail.
pub struct Exec<'w, 'a> {
    pub model: &'w Model<'a>,
    pub world: &'w mut World<'a>,
    pub owner: OwnerId,
    /// The trail the code runs for, for `at`, the freeze and `suspend`
    /// (a `fn` or `proc` body runs as its caller's); None outside a trail
    /// (a default, a guard, a `finally` body, an abort).
    pub label: Option<TrailLabel>,
    /// The file the running code is in, for node keys.
    pub file: usize,
    pub running: Running,
    /// The scope the typed expression being evaluated reads its names in
    /// (bridge.rs), set by `eval` for each expression it looks up.
    pub scope: crate::bridge::Scope<'a>,
}

/// Whose statements are running.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Running {
    /// A trail's own, each recorded as the trail's resume point.
    Trail,
    /// A `fn` or `proc` body, which never waits, so has no resume point.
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

/// The limit a tick stops with past its step budget, naming the statement
/// the trail is at.
fn over_budget(frames: &[Frame<'_>]) -> Fault {
    let at = frames.iter().rev().find_map(|f| match f {
        Frame::Block { stmts, next, .. } => stmts.get(next.saturating_sub(1)),
        _ => None,
    });
    Fault::limit(Limit::StepBudget, at.map_or("", |s| s.syntax().text()))
}

/// One step of the `for i in a..b` on top of `frames`: binds the next value
/// and runs the body, or ends the loop.
fn range_step<'a>(frames: &mut Vec<Frame<'a>>, env: &mut Env<'a>) -> Flow<'a> {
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
    env.push(binder, v);
    Flow::Push(Frame::block(*body, env.slots.len()))
}

/// One step of the `repeat` on top of `frames`.
fn repeat_step<'a>(frames: &mut Vec<Frame<'a>>, env: &Env<'a>) -> Flow<'a> {
    let Some(Frame::Repeat { left, body }) = frames.last_mut() else {
        unreachable!("the top frame is a repeat")
    };
    if *left > 0 {
        *left -= 1;
        Flow::Push(Frame::block(*body, env.slots.len()))
    } else {
        frames.pop();
        Flow::Next
    }
}

/// The steps (statements, loop heads and block ends) one tick may run, all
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
    pub fn key(&self, n: Node<'a>) -> NodeKey {
        NodeKey::of(self.file, n)
    }

    /// What the checker resolved the name at `n` to.
    pub fn res(&self, n: Node<'a>) -> Option<&'a Resolution> {
        self.model.program.resolutions.get(&self.key(n))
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
        env: &mut Env<'a>,
        base: usize,
    ) -> R<Outcome<'a>> {
        loop {
            self.world.steps += 1;
            if self.world.steps > STEPS_PER_TICK {
                return Err(over_budget(frames));
            }
            if frames.is_empty() {
                return Ok(Outcome::Done);
            }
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
                Err(e) => return Err(e),
            };
            if let Some(out) = self.apply(flow, frames, env, base)? {
                return Ok(out);
            }
        }
    }

    /// Whether the running code's owner was killed this tick; out of line,
    /// off `run`'s frame.
    #[inline(never)]
    fn killed(&self) -> bool {
        self.world.killed(self.owner)
    }

    /// One step of the frame on top of `frames`.
    fn step(&mut self, frames: &mut Vec<Frame<'a>>, env: &mut Env<'a>, base: usize) -> R<Flow<'a>> {
        match frames.last_mut() {
            Some(Frame::Block { .. }) => self.block_step(frames, env, base),
            Some(Frame::Loop { body }) => Ok(Flow::Push(Frame::block(*body, env.slots.len()))),
            Some(Frame::While { .. }) => self.while_step(frames, env, base),
            Some(Frame::Repeat { .. }) => Ok(repeat_step(frames, env)),
            Some(Frame::For { .. }) => self.for_step(frames, env),
            Some(Frame::Range { .. }) => Ok(range_step(frames, env)),
            Some(Frame::Race { .. }) => self.race_step(frames, env, base),
            Some(Frame::Suspend) => {
                // The suspension ends at the statement (04 ▸ 5).
                frames.pop();
                self.release(1);
                Ok(Flow::Next)
            }
            Some(Frame::Issue { .. }) => self.try_issue(frames, env),
            None => unreachable!("run steps only a trail with frames"),
        }
    }

    /// The next statement of the block on top of `frames`, or the block's
    /// end.
    fn block_step(
        &mut self,
        frames: &mut Vec<Frame<'a>>,
        env: &mut Env<'a>,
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
        let st = stmts[*next];
        *next += 1;
        if let (Some(label), Running::Trail) = (self.label, self.running)
            && let Some(o) = self.world.owner_mut(self.owner)
        {
            o.at.insert(label, stmt_label(&st));
        }
        self.stmt(st, env, base)
    }

    fn while_step(
        &mut self,
        frames: &mut Vec<Frame<'a>>,
        env: &mut Env<'a>,
        base: usize,
    ) -> R<Flow<'a>> {
        let Some(Frame::While { cond, body, .. }) = frames.last() else {
            unreachable!("the top frame is a while")
        };
        let (cond, body) = (*cond, *body);
        if !self.eval(cond, env, base)?.truth(cond.syntax().text())? {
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

    fn for_step(&mut self, frames: &mut [Frame<'a>], env: &mut Env<'a>) -> R<Flow<'a>> {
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
        while *over == ForOver::Pool
            && let Some(Val::Actor(Some(r))) = items.get(*next)
            && self.world.resolve(*r)?.is_none_or(|a| a.killed)
        {
            *next += 1;
        }
        if *next < items.len() {
            env.push(binder, items[*next].clone());
            *next += 1;
            Ok(Flow::Push(Frame::block(*body, env.slots.len())))
        } else {
            Ok(Flow::Pop)
        }
    }

    fn race_step(
        &mut self,
        frames: &mut Vec<Frame<'a>>,
        env: &mut Env<'a>,
        base: usize,
    ) -> R<Flow<'a>> {
        let f = frames.pop().expect("the top frame");
        Ok(match self.race_turn(f, env, base)? {
            RaceTurn::Waiting(f) => {
                frames.push(f);
                Flow::Wait(Wait::Branches)
            }
            RaceTurn::Ended(Some(body)) => Flow::Push(Frame::block(body, env.slots.len())),
            RaceTurn::Ended(None) => Flow::Next,
            RaceTurn::Exit(flow) => flow,
            RaceTurn::Stopped => Flow::Stop,
        })
    }

    /// Does what a step's flow asks; the outcome, if the run ends here.
    fn apply(
        &mut self,
        flow: Flow<'a>,
        frames: &mut Vec<Frame<'a>>,
        env: &mut Env<'a>,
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
                self.release(aborted.left);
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

    /// Pops frames down to the innermost loop, leaving any `suspend
    /// others` body on the way; whether there was a loop.
    fn unwind_to_loop(&mut self, frames: &mut Vec<Frame<'a>>, env: &mut Env<'a>) -> bool {
        let mut left = 0;
        while let Some(f) = frames.last() {
            match f {
                f if f.is_loop() => break,
                Frame::Block { env_len, .. } => env.slots.truncate(*env_len),
                Frame::Suspend => left += 1,
                _ => {}
            }
            frames.pop();
        }
        self.release(left);
        !frames.is_empty()
    }

    /// The `suspend others` on top of `frames`, reached or waiting: it
    /// issues and its body runs, or the trail waits for the suspension in
    /// force to end (04 ▸ 5).
    fn try_issue(&mut self, frames: &mut Vec<Frame<'a>>, env: &Env<'a>) -> R<Flow<'a>> {
        let Some(Frame::Issue { body }) = frames.last() else {
            unreachable!("the top frame is a suspend")
        };
        let body = *body;
        let label = self
            .label
            .ok_or_else(|| Unsupported::new("`suspend` outside a trail", body.0.text()))?;
        if !self.world.issue((self.owner, label)) {
            return Ok(Flow::Wait(Wait::Issue));
        }
        frames.pop();
        // The body runs above the marker that ends it.
        Ok(Flow::Push2(
            Frame::Suspend,
            Frame::block(body, env.slots.len()),
        ))
    }
}
