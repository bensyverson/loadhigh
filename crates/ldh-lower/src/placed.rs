//! Procs lowered in place (question 908 (a); project/2026-11-20-waiting-
//! callees.md): a `proc` whose body can stop its caller's trail or needs
//! its caller's turn, so K1's `call` and `ret` cannot carry it. No callee
//! waits (D-PROC-WAITS); what these need is the caller's own facts: whose
//! slot this is, which trail, which scene, which suspend site. So each
//! call lowers the body as the caller's statements, as `await_task` does
//! for a task. Its parameters, locals and value stay in its one static
//! frame (frames.rs): no two activations of a proc are ever live at once,
//! since D-PROC-WAITS, D-RECURSION, D-EVENT-CYCLE and
//! D-DEFAULT-SPAWNS-OWN-KIND refuse every way to start one inside another.

use ldh_ir::ast::{self, CallableKind, Origin, StmtKind};
use ldh_ir::lir::Term;

use crate::LowerError;
use crate::code::Lower;
use crate::model::Model;
use crate::statics::Slot;

/// How many procs lowered in place may nest: each copies its body into
/// its caller's, and the lowering recurses once per level.
const MAX_DEPTH: usize = 24;

/// How many statements calls in place may copy into one script. A section
/// holds 0x4000 bytes, and a statement that is not a call lowers to at
/// least four (a load and a store of a variable), so a script whose copies
/// outnumber this cannot build and is refused here by name instead of in
/// the assembler. A bound on soundness, not on tightness: a program just
/// under it can still outgrow its section.
const MAX_COPIED: usize = 0x4000 / 4;

/// Whether statement `s` is one of the five a proc can only lower in
/// place: a `goto`, an own-slot `kill`, an `emit`, a spawn, a `suspend`.
/// (A `kill e` is decided by the caller kinds; see [`placed_set`].)
fn holds_one(s: &ast::Stmt) -> bool {
    let mut spawns = false;
    ldh_ir::spawns::spawns_of(s, &mut |_| spawns = true);
    spawns
        || matches!(
            s.kind,
            StmtKind::Goto { .. }
                | StmtKind::Emit { .. }
                | StmtKind::Suspend { .. }
                | StmtKind::Kill(ast::KillTarget::SelfActor)
        )
}

/// Per callable: whether a call of it is lowered in place. A `proc` is
/// placed when its body holds, at any depth of proc calls, a `goto`, a
/// `kill` of an actor some kind that calls it can be, an `emit`, a spawn
/// or a `suspend`. So every proc calling a placed one is placed, and a K1
/// routine never calls one.
pub(crate) fn placed_set(m: &Model<'_>) -> Vec<bool> {
    let p = m.p;
    let direct: Vec<bool> = p
        .callables
        .iter()
        .enumerate()
        .map(|(id, c)| {
            if c.kind != CallableKind::Proc {
                return false;
            }
            let mut found = false;
            ldh_ir::reach::visit(&c.body.block, &mut |s| {
                found |= holds_one(s)
                    || matches!(&s.kind, StmtKind::Kill(ast::KillTarget::Actor(e))
                        if crate::kills::names_a_caller(m, id, &e.ty));
            });
            found
        })
        .collect();
    // Whether each callable reaches a direct one through any chain of
    // calls: one walk back from the direct ones along the calls, not a
    // walk of every callee per proc, which went quadratic on a chain
    // (leaf `xskPjX`).
    let mut callers: Vec<Vec<usize>> = vec![Vec::new(); p.callables.len()];
    for (id, c) in p.callables.iter().enumerate() {
        for x in ldh_ir::reach::direct_callees(p, &c.body.block) {
            callers[x.index()].push(id);
        }
    }
    let mut reaches = direct.clone();
    let mut todo: Vec<usize> = (0..direct.len()).filter(|&id| direct[id]).collect();
    while let Some(x) = todo.pop() {
        for &caller in &callers[x] {
            if !std::mem::replace(&mut reaches[caller], true) {
                todo.push(caller);
            }
        }
    }
    p.callables
        .iter()
        .zip(reaches)
        .map(|(c, r)| c.kind == CallableKind::Proc && r)
        .collect()
}

/// Whether the proc can run other code (an `emit`'s handlers, a spawn's
/// defaults) while it runs, code that may write the place a by-value
/// record or vector argument was passed by (the checker's exclusivity rule
/// holds only for a callee that runs none): such an argument is copied
/// into the frame (review rv151 S1).
fn runs_code(m: &Model<'_>, c: &ast::CallableDecl) -> bool {
    let mut found = false;
    ldh_ir::reach::visit_reach(m.p, &c.body.block, &|_| false, &mut |s| {
        found |= matches!(s.kind, StmtKind::Emit { .. });
        ldh_ir::spawns::spawns_of(s, &mut |_| found = true);
    });
    found
}

/// What a call of a proc in place keeps of its caller's names: the
/// callee's local slots and a `for` item's must not read as the caller's.
pub(crate) struct Names {
    single_refs: std::collections::HashMap<u32, usize>,
    binder_origins: std::collections::HashMap<u32, ldh_ir::ast::Origin>,
    binders: Vec<u32>,
    dead_binders: Vec<u32>,
    item: Option<(u32, usize)>,
}

impl Lower<'_> {
    /// Whether a call of proc `id` is lowered in place: a placed proc, or
    /// one with no parameters, locals or value (Pong's).
    pub(crate) fn in_place(&self, id: usize) -> bool {
        self.m.placed[id] || crate::frames::inlined(&self.m.p.callables[id])
    }

    /// A call of proc `id` lowered in place: its arguments stored in its
    /// frame, its body as the caller's statements, `return` leaving to
    /// the end; the frame's value slot, if it has one.
    pub(crate) fn call_placed(
        &mut self,
        o: &Origin,
        c: &ast::Call,
        id: usize,
    ) -> Result<Option<Slot>, LowerError> {
        if self.routine.is_some() && self.m.placed[id] {
            return Err(LowerError::Internal(format!(
                "a K1 routine calls a proc placed in its caller at {}",
                self.m.at(o)
            )));
        }
        if self.inlining.contains(&id) {
            return Err(self.unsupported("a recursive `proc` call", o));
        }
        if self.inlining.len() >= MAX_DEPTH {
            return Err(self.unsupported(
                "procs called in place nested more than 24 deep (each call copies its body into its caller's)",
                o,
            ));
        }
        let decl = &self.m.p.callables[id];
        let mut copies = 0;
        ldh_ir::reach::visit(&decl.body.block, &mut |s| {
            copies += usize::from(!matches!(s.kind, StmtKind::Call(_)));
        });
        self.copied += copies;
        if self.copied > MAX_COPIED {
            return Err(self.unsupported(
                &format!(
                    "procs called in place copying more than {MAX_COPIED} statements into one script (each call copies its body into its caller's)"
                ),
                o,
            ));
        }
        let frame = match self.statics.frames[id].clone() {
            Ok(f) => Some(f),
            Err(_) if crate::frames::inlined(decl) => None,
            Err(why) => return Err(self.unsupported(&why, o)),
        };
        let ret = frame.as_ref().and_then(|f| f.ret.clone());
        if let Some(f) = &frame {
            self.store_args(f, &c.args, o, runs_code(self.m, decl))?;
        }
        self.record_map_call(id, &c.args);
        self.note_tear_call(id);
        let names = self.mask_names();
        self.inlining.push(id);
        let exit = self.new_block(o);
        self.enter_inline(exit, self.item.is_some(), None);
        let framed = frame.is_some();
        if let Some(f) = frame {
            self.tasks.push(f);
        }
        let region = self.begin_call_region(o)?;
        let done = self.block(&decl.body.block);
        self.end_dead_region(region);
        if framed {
            self.tasks.pop();
        }
        self.leave_inline();
        self.inlining.pop();
        self.restore_names(names);
        done?;
        if self.reached() {
            self.finish(o, Term::Goto(exit));
        }
        self.enter(exit);
        Ok(ret)
    }

    /// `return v` in a placed proc: `v` into its frame's `ret` slot, which
    /// the call's statement reads once the body has not stopped.
    pub(crate) fn placed_value(
        &mut self,
        o: &Origin,
        value: Option<&ast::Expr>,
    ) -> Result<(), LowerError> {
        let Some(v) = value else { return Ok(()) };
        let ret = self.own_frame(o)?.ret.ok_or_else(|| {
            LowerError::Internal("a value returned from an inlined proc with none".into())
        })?;
        self.copy_into(o, crate::calls::abs_leaves(&ret), v)
    }

    /// The names of the caller's code that the callee's slots may collide
    /// with, set aside while the callee's body is lowered. The `for` item
    /// stays for `LeaveFor`'s sake, but under a slot no callee names.
    pub(crate) fn mask_names(&mut self) -> Names {
        let names = Names {
            single_refs: std::mem::take(&mut self.single_refs),
            binder_origins: std::mem::take(&mut self.binder_origins),
            binders: std::mem::take(&mut self.binders),
            dead_binders: std::mem::take(&mut self.dead_binders),
            item: self.item,
        };
        self.item = self.item.map(|(_, k)| (u32::MAX, k));
        names
    }

    pub(crate) fn restore_names(&mut self, names: Names) {
        self.single_refs = names.single_refs;
        self.binder_origins = names.binder_origins;
        self.binders = names.binders;
        self.dead_binders = names.dead_binders;
        self.item = names.item;
    }
}
