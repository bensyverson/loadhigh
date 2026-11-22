//! T18, `await t(args)` (patterns.md T18, Errata 38; 04 ▸ 4; ldh-interp
//! task.rs): the task's body lowered inline at the call site, in the
//! awaiting trail's script, so its first segment runs at once and its
//! waits store to the awaiting trail's record; its parameters and locals
//! in the call site's frame (frames.rs ▸ task_frames), filled as a K1
//! call's are; `return` leaves to the statement after the `await`.
//!
//! A task with a value (`let x = await t()`, `place = await t()`): its
//! `return v` stores `v` in the site's frame (placed.rs ▸ placed_value),
//! and the statement reads it from there once the body is left, as a
//! `fn` call's value is read from its `ret` slot (ldh-interp task.rs ▸
//! TaskEnd). A bare `await` drops it.

use ldh_ir::ast::{self, Callee, ExprKind, Origin, StmtKind};
use ldh_ir::lir::{Operand, ScriptOwner, Term};

use crate::LowerError;
use crate::code::Lower;

/// The task call a statement awaits, its site keyed by the statement's
/// origin: `await t()`, or `let x = await t()` and `place = await t()`
/// (04 ▸ 4; the interpreter takes an `await` as a value only there).
pub(crate) fn awaited_task(s: &ast::Stmt) -> Option<&ast::Call> {
    match &s.kind {
        StmtKind::Await(ast::Wait::Task(c)) => Some(c),
        _ => task_value(s).map(|(_, c)| c),
    }
}

/// The `await t()` a `let` or an assignment takes as its value.
pub(crate) fn task_value(s: &ast::Stmt) -> Option<(&ast::Expr, &ast::Call)> {
    let (StmtKind::Let { value, .. } | StmtKind::Assign { value, .. }) = &s.kind else {
        return None;
    };
    match &value.kind {
        ExprKind::Await(w) => match &**w {
            ast::Wait::Task(c) => Some((value, c)),
            _ => None,
        },
        _ => None,
    }
}

impl Lower<'_> {
    /// `let x = await t()` or `place = await t()`: the task first, then
    /// its value, the site frame's `ret` leaves, held for the statement's
    /// own lowering, which reads it as `value` (Lower::awaited_leaves).
    pub(crate) fn await_value(
        &mut self,
        o: &Origin,
        value: &ast::Expr,
        call: &ast::Call,
    ) -> Result<(), LowerError> {
        let ret = self
            .await_task(o, call)?
            .ok_or_else(|| LowerError::Internal("an awaited task's value with no slot".into()))?;
        self.awaited = Some((value.origin, crate::calls::abs_leaves(&ret)));
        Ok(())
    }

    /// The leaves of an awaited task's value, which its statement's
    /// `await` stored before the statement reads it; any other `await`
    /// as a value is refused by name.
    pub(crate) fn awaited_leaves(&mut self, e: &ast::Expr) -> Result<Vec<Operand>, LowerError> {
        match self.awaited.take() {
            Some((at, leaves)) if at == e.origin => Ok(leaves),
            _ => Err(self.unsupported("an `await` as a value", &e.origin)),
        }
    }

    /// `await t(args)`, and its value's slot in the site's frame, if the
    /// task has one.
    pub(crate) fn await_task(
        &mut self,
        o: &Origin,
        call: &ast::Call,
    ) -> Result<Option<crate::statics::Slot>, LowerError> {
        let Callee::Task(id) = call.callee else {
            let what = format!("an `await` of {}", crate::naming::callee(&call.callee));
            return Err(self.unsupported(&what, o));
        };
        if let ScriptOwner::Kind(k) = self.owner
            && self.statics.pooled[k]
        {
            return Err(self.unsupported(
                "an `await` in a pooled kind's code (a task's frame per slot is not built)",
                o,
            ));
        }
        if self.item.is_some() {
            return Err(self.unsupported("an `await` in a `for` body", o));
        }
        let mut path = self.task_path.clone();
        path.push(*o);
        let frame = match self.statics.task_frames.get(&path) {
            Some(Ok(f)) => f.clone(),
            Some(Err(why)) => return Err(self.unsupported(why, o)),
            None => {
                return Err(LowerError::Internal(
                    "a task call site with no frame".into(),
                ));
            }
        };
        let decl = &self.m.p.callables[id.index()];
        // A reference held in the frame across a wait keeps its slot's
        // generation where an actor can end (refs.rs; patterns.md Errata
        // 61). A record or vector passed by value is copied into the
        // frame: the task reads it across its waits, while other trails
        // may write the argument's place (review rv131 F1; the interpreter
        // copies at the `await`).
        self.store_args(&frame, &call.args, o, true)?;
        let exit = self.new_block(o);
        let ret = frame.ret.clone();
        self.task_path = path;
        self.tasks.push(frame);
        let races = self.in_race.len();
        let left = self.task_rejoins;
        self.inline_exits.push((exit, false, Some(races)));
        let done = self.block(&decl.body.block);
        self.inline_exits.pop();
        self.tasks.pop();
        self.task_path.pop();
        done?;
        if self.reached() {
            self.finish(o, Term::Goto(exit));
        }
        self.enter(exit);
        // A `return` from a later branch of a race in the task reaches
        // the exit at the walk's return to this trail's turn: no
        // temporary survives it.
        if self.task_rejoins != left {
            self.waited(false);
        }
        Ok(ret)
    }

    /// A `return` in an awaited task inside the races `in_race[from..]`,
    /// which the task entered: they are left, innermost first, and the
    /// task's exit runs at the turn of the trail that awaited it.
    pub(crate) fn task_return(
        &mut self,
        o: &Origin,
        exit: ldh_ir::lir::BlockId,
        from: usize,
    ) -> Result<(), LowerError> {
        let trail = self.in_race[from].parent;
        let back = self.cur_trail;
        self.leave_races(o, from, false)?;
        if back != trail {
            self.task_rejoins += 1;
        }
        self.rejoin_to(o, trail)?;
        self.finish(o, Term::Goto(exit));
        self.cur_trail = back;
        Ok(())
    }
}
