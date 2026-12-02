//! The built-in waits, `await say`, `fade`, `menu` and `dialog` (04 §7 ▸
//! Fonts in text, §9; 05 ▸ Text and font, Menus, Fades). Each runs as a
//! frame on its trail, [`Frame::Builtin`], stepped first in the tick its
//! `await` runs and then once in each later tick the trail runs, through
//! a wait of one tick: a `suspend` that freezes the trail freezes the wait
//! where it stands (its countdown included, 04 §7: "a trail frozen by
//! `suspend` mid-draw stops drawing and resumes where it stopped"), and a
//! `race` that ends drops it. A press in the tick a wait starts is not
//! seen, as for `wait press` (rulings ▸ Nineteenth round 4).
//!
//! What each draws is screen.rs's to read; the readings where the design
//! is silent are open questions 495 (the box and `say`), 496 (`fade`), 497
//! (`menu`) and 498 (`dialog`).

use ldh_ir::ast::{FadeDirection, Wait as AstWait};
use ldh_tables::{Scalar, Value};

use crate::error::R;
use crate::exec::{Exec, Flow};
use crate::menu::MenuRun;
use crate::say::SayRun;
use crate::task::TaskEnd;
use crate::trail::{Env, Frame, Wait};
use crate::value::Val;

/// A built-in wait in progress: what it runs, where its result goes, and
/// the tick its current part started, whose press it does not see.
pub struct Builtin<'a> {
    run: Run,
    end: TaskEnd<'a>,
    entered: Option<u32>,
    /// The statement's text, for an error's `at`.
    at: String,
}

/// What a built-in wait is doing.
pub(crate) enum Run {
    Fade {
        direction: FadeDirection,
        n: u32,
        done: u32,
    },
    Say(SayRun),
    Menu(MenuRun),
}

/// What one step of a [`Run`] came to.
pub(crate) enum Step {
    /// It waits for a later tick.
    Wait,
    /// It ended with this result.
    Done(Val),
    /// It goes on as this, starting now (a `dialog`'s choice).
    Then(Box<Run>),
}

/// `.Pick(i)` of the built-in `Choice` (04 §9; variant 0, its one field a
/// `u8`).
pub(crate) fn pick(i: usize) -> Val {
    let i = i64::try_from(i).unwrap_or(i64::MAX);
    Val::Variant(0, vec![Val::Num(Value::new(i, Scalar::U8))])
}

/// `.Back` of the built-in `Choice` (variant 1).
pub(crate) fn back() -> Val {
    Val::Variant(1, Vec::new())
}

impl<'a> Exec<'_, 'a> {
    /// `await w` of a built-in wait: its operands are evaluated now, and
    /// its frame steps for the first time in this tick.
    pub(crate) fn await_builtin(
        &mut self,
        w: &'a AstWait,
        end: TaskEnd<'a>,
        env: &mut Env,
        base: usize,
        at: &str,
    ) -> R<Flow<'a>> {
        let run = match w {
            AstWait::Fade { direction, frames } => {
                let n = self.value(frames, env, base)?.int(at)?;
                Run::Fade {
                    direction: *direction,
                    n: u32::try_from(n).unwrap_or(0),
                    done: 0,
                }
            }
            AstWait::Say { text, speed } => {
                Run::Say(self.say_run(text, speed.as_ref(), None, env, base, at)?)
            }
            AstWait::Dialog { text, choice } => {
                Run::Say(self.say_run(text, None, choice.as_ref(), env, base, at)?)
            }
            AstWait::Menu(m) => Run::Menu(self.menu_run(m, env, base, at)?),
            AstWait::Task(_) => unreachable!("task.rs runs a task call"),
        };
        Ok(Flow::Push(Frame::Builtin(Box::new(Builtin {
            run,
            end,
            entered: None,
            at: at.to_owned(),
        }))))
    }

    /// One step of the built-in wait on top of `frames`: it waits a tick,
    /// or ends, its result going where its `await` said.
    pub(crate) fn builtin_step(
        &mut self,
        frames: &mut Vec<Frame<'a>>,
        env: &mut Env,
        base: usize,
    ) -> R<Flow<'a>> {
        let Some(Frame::Builtin(mut b)) = frames.pop() else {
            unreachable!("the top frame is a built-in wait")
        };
        let ticks = self.world.ticks;
        loop {
            let fresh = b.entered.is_none_or(|t| t == ticks);
            b.entered.get_or_insert(ticks);
            let step = match &mut b.run {
                Run::Fade { direction, n, done } => self.fade_step(*direction, *n, done, fresh),
                Run::Say(s) => s.step(self, fresh, &b.at)?,
                Run::Menu(m) => m.step(self, fresh, &b.at)?,
            };
            match step {
                Step::Wait => {
                    frames.push(Frame::Builtin(b));
                    return Ok(Flow::Wait(Wait::Tick {
                        until: ticks + 1,
                        since: ticks,
                    }));
                }
                Step::Then(run) => {
                    b.run = *run;
                    b.entered = None;
                }
                Step::Done(v) => {
                    let Builtin { end, at, .. } = *b;
                    self.deliver(end, v, env, base, &at)?;
                    return Ok(Flow::Next);
                }
            }
        }
    }

    /// `fade in|out n`: after its i-th tick the screen is shifted ⌊3i ÷ n⌋
    /// (out) or 3 − ⌊3i ÷ n⌋ (in), the seamless fade's levels (04 §7), and
    /// it ends in its n-th tick (question 496); `fade 0` ends at once.
    fn fade_step(&mut self, direction: FadeDirection, n: u32, done: &mut u32, fresh: bool) -> Step {
        if fresh && n > 0 {
            return Step::Wait;
        }
        *done = (*done + 1).min(n);
        // `fade 0` is at its end level at once.
        let s = (3 * *done).checked_div(n).map_or(3, |s| s.min(3)) as u8;
        self.world.screen.shift = match direction {
            FadeDirection::Out => s,
            FadeDirection::In => 3 - s,
        };
        if *done >= n {
            Step::Done(Val::Unit)
        } else {
            Step::Wait
        }
    }

    /// A built-in wait's result, where its `await` sends it (task.rs ▸
    /// TaskEnd).
    fn deliver(&mut self, end: TaskEnd<'a>, v: Val, env: &mut Env, base: usize, at: &str) -> R<()> {
        match end {
            TaskEnd::Drop => {}
            TaskEnd::Bind(key) => env.push(key, v),
            TaskEnd::Write(place) => {
                let p = self.typed_place(place, env, base)?;
                self.write(&p, v, env, at)?;
            }
        }
        Ok(())
    }

    /// `shown(t)` in a test's condition (screen.rs).
    pub(crate) fn shown_call(
        &mut self,
        t: &'a ldh_ir::ast::Expr,
        env: &mut Env,
        base: usize,
    ) -> R<Val> {
        let glyphs = self.glyphs(t, env, base)?;
        let is = crate::screen::shown(self.model, self.world, &glyphs);
        crate::observe::shown(self.model, self.world, &glyphs, is);
        Ok(Val::Num(Value::new(i64::from(is), Scalar::Bool)))
    }

    /// `play s`: the request, which a test's `played` reads, and an
    /// inline tone's start, which the effect player makes through
    /// std.sound as the tick publishes (effects.rs).
    pub(crate) fn play_stmt(
        &mut self,
        s: &'a ldh_ir::ast::Expr,
        env: &mut Env,
        base: usize,
        at: &str,
    ) -> R<crate::exec::Flow<'a>> {
        let Val::Asset(id) = self.value(s, env, base)? else {
            return Err(crate::error::Unsupported::new(crate::value::MISTYPED, at).into());
        };
        if id == crate::value::NO_ASSET {
            return Ok(crate::exec::Flow::Next);
        }
        self.world.played.push(id);
        crate::effects::start(self.model, self.world, id);
        Ok(crate::exec::Flow::Next)
    }

    /// `music NAME`, `pause`, `rewind` or `stop` (music.rs): the song a
    /// `music` names may be a handle's value.
    pub(crate) fn music_stmt(
        &mut self,
        m: &'a ldh_ir::ast::Music,
        env: &mut Env,
        base: usize,
        at: &str,
    ) -> R<crate::exec::Flow<'a>> {
        let song = match m {
            ldh_ir::ast::Music::Play(e) => match self.value(e, env, base)? {
                Val::Asset(id) if id == crate::value::NO_ASSET => {
                    return Ok(crate::exec::Flow::Next);
                }
                Val::Asset(id) => Some(id),
                _ => return Err(crate::error::Unsupported::new(crate::value::MISTYPED, at).into()),
            },
            _ => None,
        };
        crate::music::statement(self.model, self.world, m, song);
        Ok(crate::exec::Flow::Next)
    }

    /// `played(s)`: whether a `play s` ran in the tick just run (07 ▸
    /// `ldh test`).
    pub(crate) fn played_call(
        &mut self,
        s: &'a ldh_ir::ast::Expr,
        env: &mut Env,
        base: usize,
        at: &str,
    ) -> R<Val> {
        let Val::Asset(id) = self.value(s, env, base)? else {
            return Err(crate::error::Unsupported::new(crate::value::MISTYPED, at).into());
        };
        let is = self.world.played.contains(&id);
        if id != crate::value::NO_ASSET {
            crate::observe::played(self.model, self.world, id, is);
        }
        Ok(Val::Num(Value::bool(is)))
    }
}
