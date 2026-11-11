//! Statement execution: a trail's frames run until it waits, ends or is
//! stopped (04 ▸ 3, 04 ▸ 4).

use ldh_check::{NodeKey, Resolution};
use ldh_syntax::ast::Node;

use crate::error::{DebugCheck, Fault, Limit, R, Unsupported};
use crate::memory::{OwnerId, World};
use crate::model::{Model, OwnerDef};
use crate::race::RaceTurn;
use crate::stmts::stmt_label;
use crate::trail::{Env, Frame, TrailLabel, Wait};
use crate::value::Val;

/// The context a trail runs in: the program, the state, and whose trail.
pub struct Exec<'w, 'a> {
    pub model: &'w Model<'a>,
    pub world: &'w mut World<'a>,
    pub owner: OwnerId,
    /// The trail, for `at` and the freeze; None inside a `fn` or `proc`
    /// body, which has no resume point.
    pub label: Option<TrailLabel>,
    /// The file the running code is in, for node keys.
    pub file: usize,
}

/// How a run of a trail's frames ended.
pub enum Outcome<'a> {
    Waiting(Wait<'a>),
    /// Its statements ran out.
    Done,
    /// `return` in a `fn` or `proc` body.
    Returned(Val<'a>),
    /// `goto` or the owner's own `kill`: the trail stops at once (04 ▸ 3).
    Stopped,
    /// `break` or `continue` with no loop in these frames: a race branch's,
    /// for the loop around the race.
    Break,
    Continue,
}

/// What one statement asks of the run loop.
pub(crate) enum Flow<'a> {
    Next,
    Push(Frame<'a>),
    /// Two frames, the second on top.
    Push2(Frame<'a>, Frame<'a>),
    Wait(Wait<'a>),
    Stop,
    Return(Val<'a>),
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
    let v = match ty {
        Some(t) => Val::Num(ldh_tables::Value::new(*next, *t)),
        None => Val::IntLit(*next),
    };
    *next += 1;
    env.push(binder, v);
    Flow::Push(Frame::block(*body, env.slots.len()))
}

/// The steps (statements and loop heads) one tick may run, all trails and
/// `emit` entries together, so a loop or an `emit` cycle the checker should
/// have refused stops with `Limit::StepBudget` instead of running for
/// minutes (review rv22 M12). The heaviest tick of the 19 frozen order-case
/// traces, Pong and the platformer included, runs 46 steps (measured
/// 2026-11-11 by a temporary maximum kept in `Interp::tick`, over `cargo
/// test -p ldh-interp --test it -- traces::`). A DMG frame's 70,224 cycles
/// run at most about 7,000 statements of at least 10 cycles each, about
/// 14,000 steps at two a statement, so this is some 18 times what any tick
/// the ROM can run needs, and 5,000 times the traces'.
pub const STEPS_PER_TICK: u32 = 1 << 18;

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
    /// running callable's locals start.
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
            let Some(top) = frames.last_mut() else {
                return Ok(Outcome::Done);
            };
            let flow = match top {
                Frame::Block {
                    stmts,
                    next,
                    env_len,
                } => {
                    if *next == stmts.len() {
                        env.slots.truncate(*env_len);
                        frames.pop();
                        continue;
                    }
                    let st = stmts[*next];
                    *next += 1;
                    if let Some(label) = self.label
                        && let Some(o) = self.world.owner_mut(self.owner)
                    {
                        o.at.insert(label, stmt_label(&st));
                    }
                    self.stmt(st, env, base)?
                }
                Frame::Loop { body } => Flow::Push(Frame::block(*body, env.slots.len())),
                Frame::While {
                    cond,
                    max,
                    count,
                    body,
                } => {
                    let (cond, body) = (*cond, *body);
                    if self.eval(cond, env, base)?.truth(cond.syntax().text())? {
                        let Some(Frame::While { max, count, .. }) = frames.last_mut() else {
                            unreachable!("the top frame is this while")
                        };
                        *count += 1;
                        if let Some(m) = max
                            && *count > *m
                        {
                            return Err(DebugCheck::LoopBound { max: *m }.into());
                        }
                        Flow::Push(Frame::block(body, env.slots.len()))
                    } else {
                        let _ = (max, count);
                        frames.pop();
                        Flow::Next
                    }
                }
                Frame::Repeat { left, body } => {
                    if *left > 0 {
                        *left -= 1;
                        Flow::Push(Frame::block(*body, env.slots.len()))
                    } else {
                        frames.pop();
                        Flow::Next
                    }
                }
                Frame::For {
                    binder,
                    items,
                    next,
                    body,
                    env_len,
                } => {
                    env.slots.truncate(*env_len);
                    // A slot killed this tick is skipped when the loop
                    // reaches it (04 ▸ 3, kill during iteration).
                    while let Some(Val::Actor(Some(r))) = items.get(*next)
                        && self.world.resolve(*r)?.is_none_or(|a| a.killed)
                    {
                        *next += 1;
                    }
                    if *next < items.len() {
                        env.push(binder, items[*next].clone());
                        *next += 1;
                        Flow::Push(Frame::block(*body, env.slots.len()))
                    } else {
                        frames.pop();
                        Flow::Next
                    }
                }
                Frame::Range { .. } => range_step(frames, env),
                Frame::Race { .. } => {
                    let f = frames.pop().expect("the top frame");
                    match self.race_turn(f, env, base)? {
                        RaceTurn::Waiting(f) => {
                            frames.push(f);
                            Flow::Wait(Wait::Branches)
                        }
                        RaceTurn::Ended(Some(body)) => {
                            Flow::Push(Frame::block(body, env.slots.len()))
                        }
                        RaceTurn::Ended(None) => Flow::Next,
                        RaceTurn::Exit(flow) => flow,
                        RaceTurn::Stopped => Flow::Stop,
                    }
                }
                Frame::Suspend => {
                    // The suspension ends at the statement (04 ▸ 5).
                    frames.pop();
                    self.release(1);
                    Flow::Next
                }
                Frame::Issue { .. } => self.try_issue(frames, env)?,
            };
            match flow {
                Flow::Next => {}
                Flow::Push(f) => frames.push(f),
                Flow::Push2(f, g) => {
                    frames.push(f);
                    frames.push(g);
                }
                Flow::Wait(w) => {
                    // A script's `max N` counts iterations since the last
                    // wait (04 ▸ 4).
                    for f in frames.iter_mut() {
                        if let Frame::While { count, .. } = f {
                            *count = 0;
                        }
                    }
                    return Ok(Outcome::Waiting(w));
                }
                Flow::Stop => {
                    // An aborted statement's `finally` runs (04 ▸ 4); the
                    // suspension, if this trail holds one, ends in phase 5
                    // (04 ▸ 5).
                    self.abort(frames, env, base)?;
                    return Ok(Outcome::Stopped);
                }
                Flow::Return(v) => {
                    let left = self.abort(frames, env, base)?;
                    self.release(left);
                    return Ok(Outcome::Returned(v));
                }
                Flow::Break => {
                    if !self.unwind_to_loop(frames, env) {
                        return Ok(Outcome::Break);
                    }
                    frames.pop();
                }
                Flow::Continue => {
                    if !self.unwind_to_loop(frames, env) {
                        return Ok(Outcome::Continue);
                    }
                }
            }
        }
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
            .ok_or_else(|| Unsupported::new("`suspend` outside a trail", ""))?;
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
