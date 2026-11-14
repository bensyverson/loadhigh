//! Tasks and `await` (04 ▸ 4): `await t(args)` runs task `t`'s body in the
//! awaiting trail, across its waits, as a one-branch `race` frame whose
//! branch holds the task's parameters and locals (race.rs ▸ race_turn).
//! The body sees only its own bindings: its frame's locals start at the
//! statement's, which is the base its names are found from.

use ldh_ir::ast::{Arg, Callee, Expr, ExprKind, ParamIx, Place, Wait};

use crate::error::{R, Unsupported};

use crate::exec::{Exec, Flow, Outcome};
use crate::place::PlaceRef;
use crate::race::RaceTurn;
use crate::trail::{Branch, Env, Frame, Key};

/// Where a task's result goes when it ends.
pub enum TaskEnd {
    /// `await t()` as a statement: dropped.
    Drop,
    /// `let x = await t()`.
    Bind(Key),
    /// `x = await t()`, the place resolved at the statement.
    Write(PlaceRef),
}

impl<'a> Exec<'_, 'a> {
    /// `await w`, its result going to `end`. Only a task call is run; the
    /// built-in waits (`say`, `fade`, `menu`, `dialog`) are the drawing
    /// leaf's.
    pub(crate) fn await_stmt(
        &mut self,
        w: &'a Wait,
        end: TaskEnd,
        env: &mut Env,
        base: usize,
        at: &str,
    ) -> R<Flow<'a>> {
        let Wait::Task(call) = w else {
            return Err(Unsupported::new("an `await` of a built-in wait (not run yet)", at).into());
        };
        let Callee::Task(id) = call.callee else {
            return Err(Unsupported::new(crate::value::MISTYPED, at).into());
        };
        // By-value arguments are copied at the call (04 ▸ 4, Revision 27);
        // an `inout` one aliases the caller's place.
        let mut locals = Vec::with_capacity(call.args.len());
        for (i, a) in call.args.iter().enumerate() {
            let v = match a {
                Arg::Value(x) => self.value(x, env, base)?,
                Arg::Inout(p) => crate::value::Val::Ref(Box::new(self.typed_place(p, env, base)?)),
            };
            locals.push((Key::Param(ParamIx(i as u32)), v));
        }
        let prefix = env.slots.len();
        let body = &self.model.typed.callables[id.index()].body.block;
        let frames = vec![Frame::block(body, prefix + locals.len())];
        Ok(Flow::Push(Frame::Race {
            branches: vec![Branch {
                frames,
                locals,
                wait: None,
                done: false,
            }],
            all: false,
            finally: None,
            started: false,
            prefix,
            task: Some(end),
        }))
    }

    /// `let x = e` or `x = e` whose `e` is an `await`: the statement's
    /// end, or None when `e` is no `await`.
    pub(crate) fn awaited(&self, value: &'a Expr) -> Option<&'a Wait> {
        match &value.kind {
            ExprKind::Await(w) => Some(w),
            _ => None,
        }
    }

    /// `x = await …`: the place first, as any assignment resolves it.
    pub(crate) fn await_into(
        &mut self,
        place: &'a Place,
        w: &'a Wait,
        env: &mut Env,
        base: usize,
        at: &str,
    ) -> R<Flow<'a>> {
        let p = self.typed_place(place, env, base)?;
        self.await_stmt(w, TaskEnd::Write(p), env, base, at)
    }
}

impl<'a> Exec<'_, 'a> {
    /// A task's frame whose one branch has ended as `end`: its result goes
    /// where the `await` said, and the trail goes on after the statement;
    /// a stop in the body (a `kill`, a `goto`) stops the trail.
    pub(crate) fn task_ended(
        &mut self,
        to: TaskEnd,
        end: Outcome<'a>,
        branches: Vec<Branch<'a>>,
        prefix: usize,
        env: &mut Env,
        base: usize,
    ) -> R<RaceTurn<'a>> {
        let aborted = self.abort_branches(branches, prefix, env, base)?;
        let v = match end {
            _ if aborted.stopped => return Ok(RaceTurn::Stopped),
            Outcome::Stopped => return Ok(RaceTurn::Stopped),
            Outcome::Returned(v) => v,
            Outcome::Done => crate::value::Val::Unit,
            Outcome::Break | Outcome::Continue | Outcome::Waiting(_) => {
                return Err(
                    Unsupported::new("a task body left by `break` or `continue`", "").into(),
                );
            }
        };
        match to {
            TaskEnd::Drop => {}
            TaskEnd::Bind(key) => env.push(key, v),
            TaskEnd::Write(p) => self.write(&p, v, env, "await")?,
        }
        Ok(RaceTurn::Ended)
    }
}
