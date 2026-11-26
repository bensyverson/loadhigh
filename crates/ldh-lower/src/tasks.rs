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
use ldh_ir::lir::{Compare, Cond, Op, Operand, ScriptOwner, Term};
use ldh_tables::Scalar;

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
        // A shared pair's site (shares.rs) is keyed by its first site.
        let shared = self.m.canon.sites.get(&path).cloned();
        let mut frame = match self
            .statics
            .task_frames
            .get(shared.as_ref().unwrap_or(&path))
        {
            Some(Ok(f)) => f.clone(),
            Some(Err(why)) => return Err(self.unsupported(why, o)),
            None => {
                return Err(LowerError::Internal(
                    "a task call site with no frame".into(),
                ));
            }
        };
        let decl = &self.m.p.callables[id.index()];
        // What each map parameter names here, for the reach checks of the
        // body's map reads and repaints (run_scenes.rs); the arguments are
        // read before the frame is entered, in the caller's own frame.
        frame.maps = self.task_map_names(id.index(), &call.args);
        // A reference held in the frame across a wait keeps its slot's
        // generation where an actor can end (refs.rs; patterns.md Errata
        // 61). A record or vector passed by value is copied into the
        // frame: the task reads it across its waits, while other trails
        // may write the argument's place (review rv131 F1; the interpreter
        // copies at the `await`).
        self.store_args(&frame, &call.args, o, true)?;
        if let Some(first) = shared {
            return self.await_shared(o, id.index(), first, frame);
        }
        let exit = self.new_block(o);
        let ret = frame.ret.clone();
        let mark = self.mark();
        let tear = self.tear.depth > 0;
        self.task_path = path;
        self.tasks.push(frame);
        let races = self.in_race.len();
        let left = self.task_rejoins;
        // The body numbers its locals from 0 again: a name of the awaiting
        // code (a `let o = spawn K else`) is not one of the body's.
        let names = self.mask_names();
        self.enter_inline(exit, false, Some(races));
        let done = self.block(&decl.body.block);
        self.leave_inline();
        self.restore_names(names);
        self.tasks.pop();
        self.task_path.pop();
        done?;
        if self.reached() {
            self.finish(o, Term::Goto(exit));
        }
        self.measure_copy(id.index(), self.emitted_since(mark), tear);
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

    /// A copy's size and its site, for the share threshold (shares.rs).
    fn measure_copy(&mut self, task: usize, size: usize, tear: bool) {
        let pair = self.pair(task);
        let mut measured = self.m.measured.borrow_mut();
        let n = measured.entry(pair).or_default();
        n.sites += 1;
        n.size = n.size.max(size);
        n.tear_in |= tear;
        n.tear_out |= !tear;
    }

    fn pair(&self, task: usize) -> crate::shares::Pair {
        crate::shares::Pair {
            owner: self.owner.into(),
            trail: self.own_trail,
            task,
        }
    }

    /// `await t(args)` of a shared pair, its arguments stored: its return
    /// index in the frame, then into the body, which goes on at once in
    /// this turn; the body's exit comes back to the block after
    /// (lower_shared). That block runs after whatever the body waited for,
    /// so no temporary survives to it.
    fn await_shared(
        &mut self,
        o: &Origin,
        task: usize,
        first: crate::frames::TaskPath,
        frame: crate::frames::Frame,
    ) -> Result<Option<crate::statics::Slot>, LowerError> {
        let pair = self.pair(task);
        let back = frame.back.ok_or_else(|| {
            LowerError::Internal("a shared task's frame with no return index".into())
        })?;
        let ix = match self.shared.iter().position(|b| b.pair == pair) {
            Some(ix) => ix,
            None => {
                let decl = &self.m.p.callables[task];
                let entry = self.new_block(&decl.origin);
                self.shared.push(SharedBody {
                    pair,
                    path: first,
                    entry,
                    back,
                    sites: Vec::new(),
                    done: false,
                });
                self.shared.len() - 1
            }
        };
        if self.shared[ix].done {
            return Err(LowerError::Internal(
                "an `await` of a shared task met after its body was lowered".into(),
            ));
        }
        let k = self.shared[ix].sites.len() + 1;
        if k > usize::from(u8::MAX) {
            return Err(self.unsupported("a task shared by more than 255 `await`s on one trail", o));
        }
        let cont = self.new_block(o);
        self.shared[ix].sites.push(SharedSite {
            cont,
            turn: self.turn,
            next_temp: self.next_temp,
            stage: self.literals.stage,
            tear: self.tear.depth > 0,
            maps: frame.maps.clone(),
        });
        self.op(
            o,
            Op::Copy {
                dst: Operand::Abs {
                    address: back,
                    ty: Scalar::U8,
                },
                src: Operand::Imm {
                    value: k as i64,
                    ty: Scalar::U8,
                },
            },
        );
        // The exit's test that names the block is lowered after the
        // trail's code (gotchas ▸ "Some blocks have no LIR edge").
        if self.reached() {
            self.reach(cont);
        }
        let entry = self.shared[ix].entry;
        self.finish(o, Term::Goto(entry));
        self.enter(cont);
        self.waited(true);
        Ok(frame.ret)
    }

    /// Lowers every shared body this trail's code jumped into, each once
    /// every shared body that can await it has been, so its exit knows
    /// all its sites; a body's own `await`s of shared tasks add sites.
    pub(crate) fn lower_shared_bodies(&mut self) -> Result<(), LowerError> {
        loop {
            let pending: Vec<usize> = (0..self.shared.len())
                .filter(|&i| !self.shared[i].done)
                .collect();
            let Some(&ix) = pending.iter().find(|&&i| {
                let to = self.shared[i].pair.task;
                pending.iter().all(|&j| {
                    j == i || !crate::shares::reaches(self.m.p, self.shared[j].pair.task, to)
                })
            }) else {
                if pending.is_empty() {
                    return Ok(());
                }
                return Err(LowerError::Internal(
                    "shared tasks that await each other".into(),
                ));
            };
            self.lower_shared(ix)?;
        }
    }

    /// One shared body: entered from each site's jump with the frame
    /// filled, at the turns, temporaries and staging values its sites
    /// leave it, then the exit, which tests the return index for each
    /// site but the last and goes back to that site's block.
    fn lower_shared(&mut self, ix: usize) -> Result<(), LowerError> {
        self.shared[ix].done = true;
        let body = self.shared[ix].clone();
        let decl = &self.m.p.callables[body.pair.task];
        let o = &decl.origin;
        let sites = &body.sites;
        let first = &sites[0];
        self.turn = sites.iter().skip(1).fold(first.turn, |t, s| t.join(s.turn));
        self.next_temp = sites.iter().map(|s| s.next_temp).max().unwrap_or(0);
        self.literals.stage = sites.iter().map(|s| s.stage).max().unwrap_or(0);
        let tear = std::mem::replace(&mut self.tear.depth, u32::from(first.tear));
        self.cur_trail = self.own_trail;
        let mut frames = self.frames_of(&body.path)?;
        // The body is one copy for every site, so its map parameters name
        // what any site passes.
        if let Some(last) = frames.last_mut() {
            last.maps = crate::map_args::join(sites.iter().map(|s| s.maps.as_slice()));
        }
        let tasks = (
            std::mem::replace(&mut self.tasks, frames),
            std::mem::replace(&mut self.task_path, body.path.clone()),
        );
        self.enter(body.entry);
        let exit = self.new_block(o);
        let names = self.mask_names();
        self.enter_inline(exit, false, Some(0));
        let done = self.block(&decl.body.block);
        self.leave_inline();
        self.restore_names(names);
        (self.tasks, self.task_path) = tasks;
        self.tear.depth = tear;
        done?;
        if self.reached() {
            self.finish(o, Term::Goto(exit));
        }
        self.enter(exit);
        let index = Operand::Abs {
            address: body.back,
            ty: Scalar::U8,
        };
        let (last, tested) = sites.split_last().expect("a shared body has a site");
        for (i, site) in tested.iter().enumerate() {
            let next = self.new_block(o);
            self.finish(
                o,
                Term::If {
                    cond: Cond::Compare {
                        op: Compare::Ne,
                        a: index.clone(),
                        b: Operand::Imm {
                            value: i as i64 + 1,
                            ty: Scalar::U8,
                        },
                    },
                    then: next,
                    otherwise: site.cont,
                },
            );
            self.enter(next);
        }
        self.finish(o, Term::Goto(last.cont));
        Ok(())
    }
}

/// One `await` of a shared pair: the block it goes on at, and what the
/// code around it leaves the body (lower_shared).
#[derive(Clone, Debug)]
pub(crate) struct SharedSite {
    cont: ldh_ir::lir::BlockId,
    turn: crate::code::Turn,
    next_temp: u8,
    stage: u16,
    tear: bool,
    /// What its arguments name for the body's map parameters.
    maps: Vec<(usize, Vec<crate::map_args::MapArg>)>,
}

/// A shared pair's body on this trail, and its sites so far.
#[derive(Clone, Debug)]
pub(crate) struct SharedBody {
    pair: crate::shares::Pair,
    /// Its canonical path, its first site's (shares.rs).
    path: crate::frames::TaskPath,
    entry: ldh_ir::lir::BlockId,
    /// The frame's return index.
    back: u16,
    sites: Vec<SharedSite>,
    done: bool,
}
