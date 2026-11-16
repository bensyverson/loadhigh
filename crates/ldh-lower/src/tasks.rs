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
            return Err(self.unsupported("an `await` of this", o));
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
        // A reference held across a wait is its slot's address alone, with
        // no generation check (patterns.md Errata 39, 54): sound only while
        // nothing can end the actor before the reference is read again. A
        // reference inside a record parameter or local counts too (review
        // rv131 F3), and a `recycle` pool ends actors with no `kill` (F6).
        let holds_ref = decl
            .params
            .iter()
            .map(|p| &p.ty)
            .chain(decl.body.locals.iter().map(|l| &l.ty))
            .any(|t| crate::ends::holds_ref(self.m.p, t));
        if holds_ref && crate::ends::actors_end(self.m.p) {
            return Err(self.unsupported(
                "a task holding a reference to an actor across its waits in a program where an actor can end (a `kill` or a `recycle` pool; K5's generation check)",
                o,
            ));
        }
        // A record or vector passed by value is copied into the frame: the
        // task reads it across its waits, while other trails may write the
        // argument's place (review rv131 F1; the interpreter copies at the
        // `await`).
        self.store_args(&frame, &call.args, o, true)?;
        let exit = self.new_block(o);
        self.task_path = path;
        self.tasks.push(frame);
        self.inline_exits.push((exit, false));
        let done = self.block(&decl.body.block);
        self.inline_exits.pop();
        self.tasks.pop();
        self.task_path.pop();
        done?;
        if self.is_open() {
            self.finish(o, Term::Goto(exit));
        }
        self.enter(exit);
        Ok(())
    }
}
