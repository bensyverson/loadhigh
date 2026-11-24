//! What a `finally` body may hold beyond plain writes (04 ▸ 4; ldh-interp
//! race.rs and rv66a/rv67b's probes): a `finally` may not wait
//! (D-FINALLY-EFFECT), so each of these runs to its end in the code that
//! runs the body (finals.rs ▸ run_final, at the join, an exit or phase
//! 5's abort entry), with no trail record and no byte:
//!
//! - a `race` is its first branch, which cannot wait and so wins at once
//!   (race.rs ▸ race_turn stops at the first branch done), then its own
//!   `finally`; a `par` is each branch in textual order, then its own;
//! - a `return` leaves the `finally` body only: the races entered in it
//!   are left first, their `finally` bodies run innermost first, and the
//!   code after the body goes on (rv66a F1);
//! - a `suspend` issues and ends inside the body, which nothing else runs
//!   during (no wait, `emit`, spawn, kill or `goto` there), so only its
//!   body is seen. One that would have to wait to issue, another issuer's
//!   suspension in force, is a debug check in the interpreter
//!   (`DebugCheck::ProcSuspendWaits`, 04 ▸ 5), a program with no meaning,
//!   which the ROM runs as the body.

use ldh_ir::ast::{self, Origin, StmtKind};
use ldh_ir::lir::Term;

use crate::LowerError;
use crate::code::Lower;
use crate::finals::{Final, RaceScope};

impl Lower<'_> {
    /// A `race` (`all` false) or `par` in a proc's or fn's body, which
    /// cannot wait either, so runs as one in a `finally` does. A `return`
    /// in its branches would leave the proc past its `finally` bodies
    /// (calls.rs ▸ return_stmt leaves no race), so where one has any it is
    /// refused by name.
    pub(crate) fn race_in_proc(&mut self, s: &ast::Stmt, all: bool) -> Result<(), LowerError> {
        if let StmtKind::Race {
            branches,
            finally: Some(_),
        }
        | StmtKind::Par {
            branches,
            finally: Some(_),
        } = &s.kind
            && branches.iter().flatten().any(holds_return)
        {
            return Err(self.unsupported(
                "a `return` out of a `race` or `par` with a `finally` in a proc",
                &s.origin,
            ));
        }
        self.race_in_final(s, all)
    }

    /// A `race` (`all` false) or `par` inside a `finally` body.
    pub(crate) fn race_in_final(&mut self, s: &ast::Stmt, all: bool) -> Result<(), LowerError> {
        let o = &s.origin;
        let (StmtKind::Race { branches, finally } | StmtKind::Par { branches, finally }) = &s.kind
        else {
            return Err(LowerError::Internal(format!(
                "{}: race_in_final given another statement",
                self.m.at(o)
            )));
        };
        let own = finally.as_ref().map(|body| Final {
            origin: *o,
            flag: None,
            body: body.clone(),
            tear: self.tear.depth > 0,
            task_path: self.task_path.clone(),
            spawns: self.live_spawns(),
        });
        self.in_race.push(RaceScope {
            loops: self.loops.len(),
            nested: Vec::new(),
            parent: self.cur_trail,
            branches: Vec::new(),
            end: self.end,
            finals: Vec::new(),
            own: own.clone(),
            sites: Vec::new(),
        });
        let run = if all { branches.len() } else { 1 };
        let mut out = Ok(());
        for b in branches.iter().take(run) {
            out = self.block(b);
            if out.is_err() || !self.reached() {
                break;
            }
        }
        self.in_race.pop();
        out?;
        if self.reached()
            && let Some(f) = &own
        {
            self.run_final(o, f, false)?;
        }
        Ok(())
    }

    /// A `return` in a `finally` body: the races entered in the body are
    /// left, then the code after the body runs.
    pub(crate) fn final_return(&mut self, o: &Origin) -> Result<(), LowerError> {
        let Some(&exit) = self.final_exits.last() else {
            return Err(LowerError::Internal(format!(
                "{}: a `finally`'s return outside one",
                self.m.at(o)
            )));
        };
        // run_final takes the enclosing races aside, so every race here
        // was entered in the body.
        self.leave_races(o, 0, false)?;
        self.finish(o, Term::Goto(exit));
        Ok(())
    }

    /// A `suspend` (either form) inside a `finally` body: its body.
    pub(crate) fn final_suspend(&mut self, body: &ast::Block) -> Result<(), LowerError> {
        self.block(body)
    }
}

/// Whether `s` holds a `return` that would leave the statement around it:
/// in any block it runs, a race's branches included (a `return` in a
/// `finally` leaves only that body).
fn holds_return(s: &ast::Stmt) -> bool {
    match &s.kind {
        StmtKind::Return(_) => true,
        StmtKind::Race { branches, .. } | StmtKind::Par { branches, .. } => {
            branches.iter().flatten().any(holds_return)
        }
        _ => crate::races::inner_blocks(s)
            .into_iter()
            .flatten()
            .any(holds_return),
    }
}
