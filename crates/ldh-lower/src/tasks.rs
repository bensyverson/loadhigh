//! T18, `await t(args)` (patterns.md T18, Errata 38; 04 ▸ 4; ldh-interp
//! task.rs): the task's body lowered inline at the call site, in the
//! awaiting trail's script, so its first segment runs at once and its
//! waits store to the awaiting trail's record; its parameters and locals
//! in the call site's frame (frames.rs ▸ task_frames), filled as a K1
//! call's are; `return` leaves to the statement after the `await`.

use ldh_ir::ast::{self, Callee, Origin};
use ldh_ir::lir::{ScriptOwner, Term};

use crate::LowerError;
use crate::code::Lower;

impl Lower<'_> {
    /// `await t(args)` as a statement.
    pub(crate) fn await_task(&mut self, o: &Origin, call: &ast::Call) -> Result<(), LowerError> {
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
        if self.is_open() {
            self.finish(o, Term::Goto(exit));
        }
        self.enter(exit);
        // A `return` from a later branch of a race in the task reaches
        // the exit at the walk's return to this trail's turn: no
        // temporary survives it.
        if self.task_rejoins != left {
            self.waited(false);
        }
        Ok(())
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
