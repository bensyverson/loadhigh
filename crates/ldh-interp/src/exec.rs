//! Statement execution: a trail's frames run until it waits, ends or is
//! stopped (04 ▸ 3, 04 ▸ 4).

use ldh_check::{NodeKey, Resolution};
use ldh_syntax::ast::Node;

use crate::error::{DebugCheck, R, Unsupported};
use crate::memory::{OwnerId, World};
use crate::model::{Model, OwnerDef};
use crate::race::{RaceTurn, finally_bodies};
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
}

/// What one statement asks of the run loop.
pub(crate) enum Flow<'a> {
    Next,
    Push(Frame<'a>),
    /// Two frames, the second on top.
    Push2(Frame<'a>, Frame<'a>),
    /// Frames pushed in order, the last on top.
    Frames(Vec<Frame<'a>>),
    Wait(Wait<'a>),
    Stop,
    Return(Val<'a>),
    Break,
    Continue,
}

/// A trail's statements in one turn are bounded, so a loop the checker
/// should have refused cannot hang the interpreter.
const STEPS_PER_RUN: u32 = 1 << 20;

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
        let mut steps = 0;
        loop {
            steps += 1;
            if steps > STEPS_PER_RUN {
                return Err(Unsupported::new("a turn that never waits", "").into());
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
                    while *next < items.len() {
                        match items[*next] {
                            Val::Actor(Some(r))
                                if self.world.resolve(r).is_none_or(|a| a.killed) =>
                            {
                                *next += 1
                            }
                            _ => break,
                        }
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
                Frame::Race { .. } => {
                    let f = frames.pop().expect("the top frame");
                    match self.race_turn(f, env, base)? {
                        RaceTurn::Waiting(f) => {
                            frames.push(f);
                            Flow::Wait(Wait::Branches)
                        }
                        RaceTurn::Ended(bodies) => {
                            let len = env.slots.len();
                            Flow::Frames(
                                bodies
                                    .into_iter()
                                    .rev()
                                    .map(|b| Frame::block(b, len))
                                    .collect(),
                            )
                        }
                        RaceTurn::Stopped => Flow::Stop,
                        RaceTurn::Returned(v) => Flow::Return(v),
                    }
                }
                Frame::Suspend => {
                    // The suspension ends at the statement (04 ▸ 5).
                    if self.world.suspender == self.label.map(|l| (self.owner, l)) {
                        self.world.suspender = None;
                    }
                    frames.pop();
                    Flow::Next
                }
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
                Flow::Frames(fs) => frames.extend(fs),
                Flow::Stop => {
                    // An aborted statement's `finally` runs (04 ▸ 4).
                    let mut bodies = Vec::new();
                    finally_bodies(frames, &mut bodies);
                    self.run_finally(bodies, env, base)?;
                    return Ok(Outcome::Stopped);
                }
                Flow::Return(v) => return Ok(Outcome::Returned(v)),
                Flow::Break | Flow::Continue => {
                    while let Some(f) = frames.last() {
                        if f.is_loop() {
                            break;
                        }
                        if let Frame::Block { env_len, .. } = f {
                            env.slots.truncate(*env_len);
                        }
                        frames.pop();
                    }
                    if matches!(flow, Flow::Break) {
                        frames.pop();
                    }
                }
            }
        }
    }
}
