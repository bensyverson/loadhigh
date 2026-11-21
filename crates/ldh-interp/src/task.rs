//! Tasks and `await` (04 ▸ 4): `await t(args)` runs task `t`'s body in the
//! awaiting trail, across its waits, as a one-branch `race` frame whose
//! branch holds the task's parameters and locals (race.rs ▸ race_turn).
//! The body sees only its own bindings: its frame's locals start at the
//! statement's, which is the base its names are found from.

use ldh_ir::ast::{Arg, Callee, Expr, ExprKind, ParamIx, Place, Wait};

use crate::error::{R, Unsupported};

use crate::exec::{Exec, Flow, Outcome};
use crate::race::RaceTurn;
use crate::trail::{Branch, Env, Frame, Key};

/// What a task's `inout` argument stops as: D-INOUT-IN-TASK refuses it, so
/// no checked program reaches it, and an alias held across the task's
/// waits could outlive its place.
pub(crate) const INOUT_IN_TASK: &str =
    "an `inout` argument to a task, which D-INOUT-IN-TASK refuses (a checker defect)";

/// Where a task's result goes when it ends.
pub enum TaskEnd<'a> {
    /// `await t()` as a statement: dropped.
    Drop,
    /// `let x = await t()`.
    Bind(Key),
    /// `x = await t()`: the place, resolved when the task ends, after it
    /// has run, its index included (04 ▸ 6, Revisions 100 and 144).
    Write(&'a Place),
}

impl<'a> Exec<'_, 'a> {
    /// `await w`, its result going to `end`: a task call, or a built-in
    /// wait (`say`, `fade`, `menu`, `dialog`; waits.rs).
    pub(crate) fn await_stmt(
        &mut self,
        w: &'a Wait,
        end: TaskEnd<'a>,
        env: &mut Env,
        base: usize,
        at: &str,
    ) -> R<Flow<'a>> {
        let Wait::Task(call) = w else {
            return self.await_builtin(w, end, env, base, at);
        };
        let Callee::Task(id) = call.callee else {
            return Err(Unsupported::new(crate::value::MISTYPED, at).into());
        };
        // By-value arguments are copied at the call (04 ▸ 4, Revision 27).
        let mut locals = Vec::with_capacity(call.args.len());
        for (i, a) in call.args.iter().enumerate() {
            let v = match a {
                Arg::Value(x) => self.value(x, env, base)?,
                Arg::Inout(_) => return Err(Unsupported::new(INOUT_IN_TASK, at).into()),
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

    /// `x = await …`: the task runs first and the place is resolved when it
    /// ends, as any assignment reads its place after its right side (04 ▸
    /// 6, Revisions 100 and 144). The desugarer hoists `xs[k] = await …`
    /// into a hidden local (rv71_probes.rs ▸
    /// rv71_await_reads_its_place_after_the_task), and the suite reaches
    /// here only with a plain name, whose resolution reads nothing the task
    /// could change; the order is the design's all the same.
    pub(crate) fn await_into(
        &mut self,
        place: &'a Place,
        w: &'a Wait,
        env: &mut Env,
        base: usize,
        at: &str,
    ) -> R<Flow<'a>> {
        self.await_stmt(w, TaskEnd::Write(place), env, base, at)
    }
}

impl<'a> Exec<'_, 'a> {
    /// A task's frame whose one branch has ended as `end`: its result goes
    /// where the `await` said, and the trail goes on after the statement;
    /// a stop in the body (a `kill`, a `goto`) stops the trail. A body that
    /// reached its end where a result is bound or written is D-NO-RETURN's
    /// stop (a checker defect); a dropped one needs no value.
    pub(crate) fn task_ended(
        &mut self,
        to: TaskEnd<'a>,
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
            Outcome::Done if !matches!(to, TaskEnd::Drop) => {
                return Err(crate::call::no_return(""));
            }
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
            TaskEnd::Write(place) => {
                let p = self.typed_place(place, env, base)?;
                self.write(&p, v, env, "await")?;
            }
        }
        Ok(RaceTurn::Ended)
    }
}
