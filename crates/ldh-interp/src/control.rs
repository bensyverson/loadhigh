//! The statements that wait or move control between trails and owners:
//! `yield`, `wait`, `kill`, `goto`, `emit`, `race` and `par`, and `suspend
//! others` (04 ▸ 3, 04 ▸ 4, 04 ▸ 5).

use ldh_ir::ast::{EventId, Expr, KillTarget, SceneId, Stmt, StmtKind, Suspended, WaitFor};

use crate::error::{DebugCheck, Fault, Limit, R, Unsupported};
use crate::exec::{Exec, Flow};
use crate::memory::OwnerId;
use crate::stmts::not_yet;
use crate::trail::{Branch, Env, Frame, Stmts, TrailLabel, Wait};
use crate::value::Val;

impl<'a> Exec<'_, 'a> {
    pub(crate) fn control_stmt(&mut self, st: &'a Stmt, env: &mut Env, base: usize) -> R<Flow<'a>> {
        let at = self.text(&st.origin);
        match &st.kind {
            StmtKind::Wait(w) => self.wait(w, at, env, base),
            StmtKind::Kill(k) => self.kill_stmt(k, env, base),
            StmtKind::Goto { scene, .. } => Ok(self.goto_stmt(*scene)),
            StmtKind::Emit { event, args } => self.emit_stmt(*event, args, env, base),
            StmtKind::Race { branches, finally } => Ok(race_stmt(false, branches, finally, env)),
            StmtKind::Par { branches, finally } => Ok(race_stmt(true, branches, finally, env)),
            StmtKind::Suspend { which, body } => {
                let only = self.suspended_groups(which, at)?;
                suspend_stmt(only, body, self.label, at)
            }
            // Sound is not in the trace's compared state (06 ▸ Trace format).
            StmtKind::Play(_) | StmtKind::Music(_) => Ok(Flow::Next),
            StmtKind::Text(t) => self.text_stmt(t, env, base),
            StmtKind::Match { scrutinee, arms } => self.match_stmt(scrutinee, arms, env, base, at),
            StmtKind::Await(w) => self.await_stmt(w, crate::task::TaskEnd::Drop, env, base, at),
            // The test runner carries it out between ticks (test_run.rs).
            StmtKind::Test(_) => Ok(Flow::Wait(Wait::Harness(st))),
            StmtKind::Cut { .. } | StmtKind::AllowTear(_) | StmtKind::Anim(_) => Err(not_yet(at)),
            // `stmt` and `other_stmt` send these elsewhere.
            StmtKind::Let { .. }
            | StmtKind::Destructure { .. }
            | StmtKind::Assign { .. }
            | StmtKind::Call(_)
            | StmtKind::If { .. }
            | StmtKind::Guard { .. }
            | StmtKind::While { .. }
            | StmtKind::Repeat { .. }
            | StmtKind::For { .. }
            | StmtKind::Break
            | StmtKind::Continue
            | StmtKind::Return(_)
            | StmtKind::Spawn { .. } => Err(Unsupported::new(crate::value::MISTYPED, at).into()),
            // Never met: a tree holding an Error is refused before it runs
            // (lib.rs ▸ Interp::new).
            StmtKind::Error => Err(Unsupported::new(crate::REFUSED, at).into()),
        }
    }

    fn wait(&mut self, w: &'a WaitFor, at: &str, env: &mut Env, base: usize) -> R<Flow<'a>> {
        let since = self.world.ticks;
        let count = match w {
            WaitFor::Yield => {
                return Ok(Flow::Wait(Wait::Tick {
                    until: since + 1,
                    since,
                }));
            }
            // Already true costs nothing (04 ▸ 3).
            WaitFor::Until(c) => {
                return Ok(if self.value(c, env, base)?.truth(at)? {
                    Flow::Next
                } else {
                    Flow::Wait(Wait::Until(c))
                });
            }
            WaitFor::Press(button) => {
                return Ok(Flow::Wait(Wait::Press {
                    button: *button,
                    since,
                }));
            }
            WaitFor::Release(button) => {
                return Ok(Flow::Wait(Wait::Release {
                    button: *button,
                    since,
                }));
            }
            WaitFor::Frames(n) => self.value(n, env, base)?.int(at)?,
        };
        let count = u32::try_from(count).map_err(|_| {
            let limit = if count < 0 {
                Limit::NegativeWait
            } else {
                Limit::CountTooLarge
            };
            Fault::limit(limit, at)
        })?;
        // A zero period is a mistake, as D-WAIT-ZERO says of a constant 0
        // (04 ▸ 4; rulings ▸ Fiftieth round 2).
        if count == 0 {
            return Err(DebugCheck::WaitZero.into());
        }
        // A wait past the last tick a run can reach never ends; saturating
        // keeps it so.
        Ok(Flow::Wait(Wait::Tick {
            until: since.saturating_add(count),
            since,
        }))
    }

    fn kill_stmt(&mut self, k: &'a KillTarget, env: &mut Env, base: usize) -> R<Flow<'a>> {
        let e = match k {
            KillTarget::SelfActor => {
                self.kill(self.owner);
                return Ok(Flow::Stop);
            }
            KillTarget::Actor(e) => e,
        };
        match self.value(e, env, base)? {
            Val::Actor(Some(r)) => {
                if self.world.resolve(r)?.is_none() {
                    return Err(DebugCheck::DeadActor.into());
                }
                self.kill(r.into());
                Ok(if OwnerId::from(r) == self.owner {
                    Flow::Stop
                } else {
                    Flow::Next
                })
            }
            _ => Err(DebugCheck::DeadActor.into()),
        }
    }

    fn goto_stmt(&mut self, scene: SceneId) -> Flow<'a> {
        // The change is phase 5's, and the issuing trail stops (04 ▸ 3).
        // That the first `goto` of a tick wins is this interpreter's choice:
        // 04 does not say, and a second one reached through a proc from a
        // `finally` is open question 365.
        self.world.goto.get_or_insert(scene.index());
        Flow::Stop
    }

    /// `emit E(args)`, the arguments each of its payload's type already
    /// (the typed AST fitted them). They are evaluated in a helper that has
    /// returned before the handlers run, off the frame each nested `emit`
    /// stacks (depth.rs). A trail whose own slot a handler it entered
    /// killed stops when the `emit` returns: exec.rs ▸ run's test after
    /// every statement (04 ▸ 3; questions 320 and 366).
    fn emit_stmt(
        &mut self,
        event: EventId,
        args: &'a [Expr],
        env: &mut Env,
        base: usize,
    ) -> R<Flow<'a>> {
        let vals = self.emit_args(args, env, base)?;
        self.emit(event, vals)?;
        Ok(Flow::Next)
    }

    #[inline(never)]
    fn emit_args(&mut self, args: &'a [Expr], env: &mut Env, base: usize) -> R<Vec<Val>> {
        let mut vals = Vec::with_capacity(args.len());
        for a in args {
            vals.push(self.value(a, env, base)?);
        }
        Ok(vals)
    }
}

/// A `suspend` statement; `label` is the trail it would issue as, None
/// outside a trail (a phase-5 abort's `finally`, a default).
fn suspend_stmt<'a>(
    only: Option<u64>,
    body: Stmts<'a>,
    label: Option<TrailLabel>,
    at: &str,
) -> R<Flow<'a>> {
    if label.is_none() {
        return Err(Unsupported::new("`suspend` outside a trail", at).into());
    }
    // It issues, or waits to, on the run loop's next step.
    Ok(Flow::Push(Frame::Issue { body, only }))
}

impl Exec<'_, '_> {
    /// What a `suspend` freezes: None for `suspend others`; for `suspend
    /// K, …` the bit set of the walk groups (single and pooled) of the
    /// kinds named (open question 429).
    fn suspended_groups(&self, which: &Suspended, at: &str) -> R<Option<u64>> {
        let Suspended::Kinds(kinds) = which else {
            return Ok(None);
        };
        let mut mask = 0u64;
        for (i, g) in self.model.groups.iter().enumerate() {
            if kinds.iter().any(|k| k.index() == g.kind) {
                if i >= 64 {
                    return Err(Unsupported::new("`suspend K` past 64 walk groups", at).into());
                }
                mask |= 1 << i;
            }
        }
        Ok(Some(mask))
    }
}

/// `race` or `par` (`all`): a frame whose branches have not had their
/// first turn.
fn race_stmt<'a>(
    all: bool,
    blocks: &'a [Vec<Stmt>],
    finally: &'a Option<Vec<Stmt>>,
    env: &Env,
) -> Flow<'a> {
    let prefix = env.slots.len();
    let branches = blocks
        .iter()
        .map(|b| Branch {
            frames: vec![Frame::block(b, prefix)],
            locals: Vec::new(),
            wait: None,
            done: false,
        })
        .collect();
    Flow::Push(Frame::Race {
        branches,
        all,
        finally: finally.as_deref(),
        started: false,
        prefix,
        task: None,
    })
}
