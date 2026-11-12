//! The statements that wait or move control between trails and owners:
//! `yield`, `wait`, `kill`, `goto`, `emit`, `race` and `par`, and `suspend
//! others` (04 ▸ 3, 04 ▸ 4, 04 ▸ 5).

use ldh_syntax::ast::{self, Node, Stmt, StmtKind};

use crate::error::{DebugCheck, Fault, Limit, R, Unsupported};
use crate::exec::{Exec, Flow};
use crate::memory::OwnerId;
use crate::model::button;
use crate::stmts::not_yet;
use crate::trail::{Branch, Env, Frame, Wait};
use crate::value::Val;

impl<'a> Exec<'_, 'a> {
    pub(crate) fn control_stmt(
        &mut self,
        kind: StmtKind,
        st: Stmt<'a>,
        n: Node<'a>,
        env: &mut Env<'a>,
        base: usize,
    ) -> R<Flow<'a>> {
        match kind {
            StmtKind::Yield => Ok(Flow::Wait(Wait::Tick {
                until: self.world.ticks + 1,
                since: self.world.ticks,
            })),
            StmtKind::Wait => self.wait(n, env, base),
            StmtKind::Kill => self.kill_stmt(n, env, base),
            StmtKind::Goto => self.goto_stmt(n),
            StmtKind::Emit => self.emit_stmt(n, env, base),
            StmtKind::Race | StmtKind::Par => Ok(race_stmt(kind, st, n, env)),
            StmtKind::Suspend => self.suspend_stmt(st, n),
            _ => Err(not_yet(n)),
        }
    }

    fn wait(&mut self, n: Node<'a>, env: &mut Env<'a>, base: usize) -> R<Flow<'a>> {
        let at = n.text();
        let since = self.world.ticks;
        let first = Stmt::cast(n).and_then(|s| s.exprs().next());
        if n.has_word("until") {
            let c = self.need(first, at)?;
            // Already true costs nothing (04 ▸ 3).
            return Ok(if self.eval(c, env, base)?.truth(at)? {
                Flow::Next
            } else {
                Flow::Wait(Wait::Until(c))
            });
        }
        let words: Vec<&str> = n.words().map(|w| w.text).collect();
        if let ["wait", edge @ ("press" | "release"), b] = words.as_slice() {
            let button = button(b).ok_or_else(|| Unsupported::new("a button", at))?;
            return Ok(Flow::Wait(if *edge == "press" {
                Wait::Press { button, since }
            } else {
                Wait::Release { button, since }
            }));
        }
        let count = self.eval(self.need(first, at)?, env, base)?.int(at)?;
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

    fn kill_stmt(&mut self, n: Node<'a>, env: &mut Env<'a>, base: usize) -> R<Flow<'a>> {
        let Some(e) = Stmt::cast(n).and_then(|s| s.exprs().next()) else {
            self.kill(self.owner);
            return Ok(Flow::Stop);
        };
        match self.eval(e, env, base)? {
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

    fn goto_stmt(&mut self, n: Node<'a>) -> R<Flow<'a>> {
        let target = n.words().nth(1).map(|w| w.text).unwrap_or("");
        let s = self
            .model
            .scene(target)
            .ok_or_else(|| Unsupported::new("a scene", n.text()))?;
        // The change is phase 5's, and the issuing trail stops (04 ▸ 3).
        // That the first `goto` of a tick wins is this interpreter's choice:
        // 04 does not say, and a second one reached through a proc from a
        // `finally` is open question 365.
        self.world.goto.get_or_insert(s);
        Ok(Flow::Stop)
    }

    /// `emit name(args)`. The arguments are evaluated in a helper that has
    /// returned before the handlers run, off the frame each nested `emit`
    /// stacks (depth.rs). A trail whose own slot a handler it entered
    /// killed stops when the `emit` returns, as at its own `kill self`
    /// (04 ▸ 3; rulings ▸ Fiftieth round 1). A slot killed before the
    /// `emit` (a `finally` run for a dead slot) goes on (review rv27 F1).
    fn emit_stmt(&mut self, n: Node<'a>, env: &mut Env<'a>, base: usize) -> R<Flow<'a>> {
        let vals = self.emit_args(n, env, base)?;
        let was_killed = self.world.killed(self.owner);
        self.emit(n.words().nth(1).map_or("", |w| w.text), vals)?;
        Ok(if !was_killed && self.world.killed(self.owner) {
            Flow::Stop
        } else {
            Flow::Next
        })
    }

    fn emit_args(&mut self, n: Node<'a>, env: &mut Env<'a>, base: usize) -> R<Vec<Val<'a>>> {
        let at = n.text();
        let mut vals = Vec::new();
        for a in ast::Node::child(n, ldh_syntax::NodeKind::Args)
            .into_iter()
            .flat_map(|a| a.children())
        {
            let arg = ast::Arg::cast(a).and_then(|a| a.value());
            vals.push(self.eval(self.need(arg, at)?, env, base)?);
        }
        Ok(vals)
    }

    fn suspend_stmt(&mut self, st: Stmt<'a>, n: Node<'a>) -> R<Flow<'a>> {
        let at = n.text();
        if !n.has_word("others") {
            return Err(Unsupported::new("`suspend` of named kinds (stage C)", at).into());
        }
        // It issues, or waits to, on the run loop's next step.
        Ok(Flow::Push(Frame::Issue {
            body: self.need(st.blocks().next(), at)?,
        }))
    }
}

/// `race` or `par`: a frame whose branches have not had their first turn.
fn race_stmt<'a>(kind: StmtKind, st: Stmt<'a>, n: Node<'a>, env: &Env<'a>) -> Flow<'a> {
    let mut blocks: Vec<_> = st.blocks().collect();
    let finally = if n.has_word("finally") {
        blocks.pop()
    } else {
        None
    };
    let prefix = env.slots.len();
    let branches = blocks
        .into_iter()
        .map(|b| Branch {
            frames: vec![Frame::block(b, prefix)],
            locals: Vec::new(),
            wait: None,
            done: false,
        })
        .collect();
    Flow::Push(Frame::Race {
        branches,
        all: kind == StmtKind::Par,
        finally,
        started: false,
        prefix,
    })
}
