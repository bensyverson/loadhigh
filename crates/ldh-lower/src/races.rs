//! `race` (04 ▸ 4; patterns.md T12, T13 and §8; 06 ▸ Trails): each branch
//! after the first runs on a trail record of its own, R or T by its own
//! waits, and the first on its parent trail. A branch's records follow
//! its parent's in the walk, each with the records of the races nested in
//! it right after it, so the walk visits them in the order the
//! interpreter's race turn runs the branches: the first branch (and what
//! is nested in it), then each later one in textual order. The fork
//! stores each later branch's resume and falls into the first; the
//! winner nulls the records of every branch of the race and of every race
//! nested in one. The first branch then jumps to the join; a later one
//! stores the join in the parent's record and the walk goes back to the
//! parent's turn to run it (Term::Rejoin; patterns.md Errata 35), since
//! the interpreter runs the join in the parent's turn, and a fork the
//! join reaches must store records the walk has yet to visit.
//!
//! A `par` (04 ▸ 4) runs its branches the same way and ends with its last
//! branch: its byte (finals.rs) counts the branches not done, and a branch
//! that ends with others left ends its record (the first, its parent's);
//! the last one ends the statement as a race's winner does. A `finally`,
//! and the exits that leave either statement, are finals.rs's.

use ldh_check::Waits;
use ldh_ir::ast::{self, Origin, StmtKind, WaitFor};
use ldh_ir::lir::{Cond, EndAction, Op, Operand, Term, Trigger};

use crate::LowerError;
use crate::code::{Lower, Turn};
use crate::finals::{Final, RaceScope};
use crate::model::{Model, TrailSrc};
use crate::waits::first_waits;

/// One `race`'s trails, as indexes in its owner's trails.
#[derive(Clone, Debug)]
pub(crate) struct RaceTrails {
    /// The `race` statement's file and start.
    pub at: (u32, u32),
    /// The `await`s that reach it from its trail's code, when it is in a
    /// task (frames.rs ▸ TaskPath): a task's body is lowered once per
    /// call site, so each site's races have trails of their own.
    pub path: crate::frames::TaskPath,
    /// The trail running the code around it, whose turn the join runs at.
    pub parent: usize,
    /// The trail of each branch after the first.
    pub branches: Vec<usize>,
    /// Every trail of the race's branches and of every race nested in
    /// them: what its winner nulls.
    pub nested: Vec<usize>,
}

fn rank(w: Waits) -> u8 {
    match w {
        Waits::Never => 0,
        Waits::Untimed => 1,
        Waits::Timed => 2,
    }
}

fn max(a: Waits, b: Waits) -> Waits {
    if rank(b) > rank(a) { b } else { a }
}

/// The waits that store to the record of the trail running `block`: a
/// `race`'s first branch is on it, its later ones are not. A call never
/// waits (a `proc` or `fn`, 04 ▸ 4); None for an `await` or a `cut`,
/// which the code lowering refuses by name.
pub(crate) fn record_waits(p: &ast::Program, block: &ast::Block) -> Option<Waits> {
    let mut w = Waits::Never;
    for s in block {
        w = max(w, stmt_waits(p, s)?);
    }
    Some(w)
}

fn stmt_waits(p: &ast::Program, s: &ast::Stmt) -> Option<Waits> {
    let blocks = |bs: &[&ast::Block]| -> Option<Waits> {
        let mut w = Waits::Never;
        for b in bs {
            w = max(w, record_waits(p, b)?);
        }
        Some(w)
    };
    Some(match &s.kind {
        StmtKind::Wait(WaitFor::Frames(_)) => Waits::Timed,
        StmtKind::Wait(_) => Waits::Untimed,
        StmtKind::Cut { body, .. } => max(Waits::Timed, blocks(&[body])?),
        StmtKind::Await(_) => return None,
        StmtKind::Let { value, .. } | StmtKind::Assign { value, .. }
            if matches!(value.kind, ast::ExprKind::Await(_)) =>
        {
            return None;
        }
        StmtKind::If {
            then, otherwise, ..
        } => {
            let mut bs = vec![then];
            bs.extend(otherwise.iter());
            blocks(&bs)?
        }
        StmtKind::Guard { otherwise, .. } => blocks(&[otherwise])?,
        StmtKind::Match { arms, .. } => blocks(&arms.iter().map(|a| &a.body).collect::<Vec<_>>())?,
        StmtKind::While { body, .. }
        | StmtKind::Repeat { body, .. }
        | StmtKind::For { body, .. }
        | StmtKind::Suspend { body, .. }
        | StmtKind::AllowTear(body) => blocks(&[body])?,
        StmtKind::Race { branches, .. } | StmtKind::Par { branches, .. } => {
            blocks(&branches.iter().take(1).collect::<Vec<_>>())?
        }
        StmtKind::Spawn {
            otherwise: Some(b), ..
        } => blocks(&[b])?,
        _ => Waits::Never,
    })
}

/// The blocks a statement holds that run on its own trail, a `race`'s
/// later branches aside.
pub(crate) fn inner_blocks(s: &ast::Stmt) -> Vec<&ast::Block> {
    match &s.kind {
        StmtKind::If {
            then, otherwise, ..
        } => {
            let mut bs = vec![then];
            bs.extend(otherwise.iter());
            bs
        }
        StmtKind::Guard { otherwise, .. } => vec![otherwise],
        StmtKind::Match { arms, .. } => arms.iter().map(|a| &a.body).collect(),
        StmtKind::While { body, .. }
        | StmtKind::Repeat { body, .. }
        | StmtKind::For { body, .. }
        | StmtKind::Suspend { body, .. }
        | StmtKind::AllowTear(body)
        | StmtKind::Cut { body, .. } => vec![body],
        StmtKind::Spawn {
            otherwise: Some(b), ..
        } => vec![b],
        _ => Vec::new(),
    }
}

impl<'a> Model<'a> {
    /// Appends the trails of the `race`s in `block` (run by the trail
    /// `parent` of `out`, reached through the `await`s `path`) in walk
    /// order, and each race's trails to `races`. An awaited task's races
    /// are the awaiting trail's, as its body is lowered there (tasks.rs).
    pub(crate) fn branch_trails(
        &self,
        block: &'a ast::Block,
        parent: usize,
        path: &crate::frames::TaskPath,
        out: &mut Vec<TrailSrc<'a>>,
        races: &mut Vec<RaceTrails>,
    ) -> Result<(), LowerError> {
        for s in block {
            if let StmtKind::Await(ast::Wait::Task(call)) = &s.kind
                && let ast::Callee::Task(id) = call.callee
                && path.len() < crate::frames::TASK_DEPTH
            {
                let mut inner = path.clone();
                inner.push(s.origin);
                let body = &self.p.callables[id.index()].body.block;
                self.branch_trails(body, parent, &inner, out, races)?;
                continue;
            }
            let (StmtKind::Race { branches, .. } | StmtKind::Par { branches, .. }) = &s.kind else {
                for b in inner_blocks(s) {
                    self.branch_trails(b, parent, path, out, races)?;
                }
                continue;
            };
            let start = out.len();
            if let Some(first) = branches.first() {
                self.branch_trails(first, parent, path, out, races)?;
            }
            let (_, line) = self.position(&s.origin);
            let mut ids = Vec::new();
            for (i, b) in branches.iter().enumerate().skip(1) {
                let id = out.len();
                ids.push(id);
                out.push(self.branch(s, b, format!("race@{line} branch {}", i + 1))?);
                self.branch_trails(b, id, path, out, races)?;
            }
            races.push(RaceTrails {
                at: (s.origin.file.0, s.origin.span.start),
                path: path.clone(),
                parent,
                branches: ids,
                nested: (start..out.len()).collect(),
            });
        }
        Ok(())
    }

    fn branch(
        &self,
        race: &'a ast::Stmt,
        block: &'a ast::Block,
        name: String,
    ) -> Result<TrailSrc<'a>, LowerError> {
        let waits = record_waits(self.p, block).ok_or_else(|| LowerError::Unsupported {
            what: "a `race` branch that awaits or cuts".into(),
            at: self.at(&race.origin),
        })?;
        Ok(TrailSrc {
            name,
            trigger: Trigger::Branch,
            block,
            when: None,
            origin: &race.origin,
            binders: Vec::new(),
            waits,
            record_waits: waits,
            first: first_waits(self.p, block),
        })
    }

    /// The parent trail of the `race` whose later branch is `owner`'s
    /// trail `j`: where the walk goes back to when that branch wins.
    pub(crate) fn branch_parent(&self, owner: ldh_ir::lir::ScriptOwner, j: usize) -> Option<usize> {
        self.races
            .iter()
            .find(|(w, r)| *w == owner && r.branches.contains(&j))
            .map(|(_, r)| r.parent)
    }

    /// The trails of the `race` at `o` in `owner`'s code, reached through
    /// the `await`s `path`.
    pub(crate) fn race_at(
        &self,
        owner: ldh_ir::lir::ScriptOwner,
        path: &crate::frames::TaskPath,
        o: &Origin,
    ) -> Option<&RaceTrails> {
        self.races
            .iter()
            .find(|(w, r)| *w == owner && r.at == (o.file.0, o.span.start) && r.path == *path)
            .map(|(_, r)| r)
    }
}

impl Lower<'_> {
    /// T12, the branches, and T13 at each branch's end; a `par`'s count
    /// and a `finally` (finals.rs).
    pub(crate) fn race_stmt(&mut self, s: &ast::Stmt, all: bool) -> Result<(), LowerError> {
        let o = &s.origin;
        let (StmtKind::Race { branches, .. } | StmtKind::Par { branches, .. }) = &s.kind else {
            return Err(LowerError::Internal(format!(
                "{}: race_stmt given another statement",
                self.m.at(o)
            )));
        };
        if !self.final_exits.is_empty() {
            return self.race_in_final(s, all);
        }
        // A proc's or fn's body cannot wait (D-PROC-WAITS): its races, in
        // a K1 routine or a proc lowered in place (`inlining`; a task's
        // body, also lowered in place, has trails of its own), have no
        // trails and run as a `finally`'s do (finally_stmts.rs).
        if self.routine.is_some() || !self.inlining.is_empty() {
            return self.race_in_proc(s, all);
        }
        if self.item.is_some() {
            return Err(self.unsupported("a `race` in a `for` body", o));
        }
        if self.turn.nested {
            return Err(self.unsupported(
                "a `race` an `emit` or phase 4 can reach before the handler waits",
                o,
            ));
        }
        let Some(trails) = self.m.race_at(self.owner, &self.task_path, o).cloned() else {
            return Err(LowerError::Internal(format!(
                "{}: a `race` with no trails",
                self.m.at(o)
            )));
        };
        let sites = self.reserve_branch_sites(branches);
        let own = self.final_of(s)?;
        let finals: Vec<Final> = self.nested_finals(branches.iter())?;
        let count = if all {
            Some(self.repeat_counter(o)?)
        } else {
            None
        };
        if let Some(byte) = count
            .clone()
            .or_else(|| own.as_ref().and_then(|f| f.flag.clone()))
        {
            let value = if all { branches.len() as i64 } else { 1 };
            self.op(
                o,
                Op::Copy {
                    dst: byte.clone(),
                    src: Operand::Imm {
                        value,
                        ty: byte.ty(),
                    },
                },
            );
        }
        let entries: Vec<_> = trails.branches.iter().map(|_| self.new_block(o)).collect();
        self.op(
            o,
            Op::Fork {
                branches: trails
                    .branches
                    .iter()
                    .copied()
                    .zip(entries.iter().copied())
                    .collect(),
            },
        );
        let join = self.new_block(o);
        let parent = self.cur_trail;
        if parent != trails.parent {
            return Err(LowerError::Internal(format!(
                "{}: a `race` run by trail {parent}, modeled under {}",
                self.m.at(o),
                trails.parent
            )));
        }
        let end = self.end;
        self.end = EndAction::Null;
        self.in_race.push(RaceScope {
            loops: self.loops.len(),
            nested: trails.nested.clone(),
            parent,
            branches: trails.branches.clone(),
            end,
            finals: finals.clone(),
            own: own.clone(),
            sites: sites.clone(),
        });
        let done = |l: &mut Self, first: bool| {
            if !l.is_open() {
                return;
            }
            if let Some(c) = &count {
                // A `par` branch that ends with others left ends its
                // record; the last ends the statement.
                l.op(
                    o,
                    Op::Bin {
                        op: ldh_ir::lir::Arith::Sub,
                        dst: c.clone(),
                        a: c.clone(),
                        b: Operand::Imm {
                            value: 1,
                            ty: c.ty(),
                        },
                    },
                );
                let (more, last) = (l.new_block(o), l.new_block(o));
                l.finish(
                    o,
                    Term::If {
                        cond: Cond::Truthy(c.clone()),
                        then: more,
                        otherwise: last,
                    },
                );
                l.enter(more);
                l.finish(o, Term::End(EndAction::Null));
                l.enter(last);
            }
            l.op(
                o,
                Op::Abort {
                    trails: trails.nested.clone(),
                },
            );
            l.clear_branch_sites(o, &sites);
            if first {
                l.finish(o, Term::Goto(join));
            } else {
                // Not the parent's record: Rejoin stores the join there,
                // zeroing the timer a first branch's `wait N` may count.
                l.finish(
                    o,
                    Term::Rejoin {
                        trail: parent,
                        join,
                    },
                );
            }
        };
        // The first branch runs on at once, on the parent trail.
        let mut out = self.block(&branches[0]);
        if out.is_ok() {
            done(self, true);
        }
        for ((b, &trail), &entry) in branches[1..].iter().zip(&trails.branches).zip(&entries) {
            if out.is_err() {
                break;
            }
            // A later branch first runs at its own record's turn, after
            // the parent's in this tick's walk: no temporary survives.
            self.cur_trail = trail;
            self.blocks[entry].trail = Some(trail);
            self.enter(entry);
            self.waited(false);
            out = self.block(b);
            if out.is_ok() {
                done(self, false);
            }
        }
        self.in_race.pop();
        self.cur_trail = parent;
        self.end = end;
        out?;
        // The join runs at the parent's turn: the first branch's, or the
        // walk's return to it after a later branch won; then the losers'
        // nested `finally` bodies, and the statement's own.
        self.enter(join);
        self.waited(false);
        self.turn = Turn::OWN;
        for f in &finals {
            self.run_final(o, f, true)?;
        }
        if let Some(f) = &own {
            self.run_final(o, f, false)?;
        }
        Ok(())
    }

    /// `goto` (T15): the trail ends here, after the races it is in, their
    /// `finally` bodies run innermost first; from a later branch, at its
    /// parent's turn, so the whole trail stops (ldh-interp control.rs ▸
    /// goto_stmt's Stop; review rv166 F1). A `seamless` one carries its
    /// fade (seamless.rs).
    pub(crate) fn goto_stmt(
        &mut self,
        o: &Origin,
        scene: ast::SceneId,
        seamless: Option<ast::Seamless>,
    ) -> Result<(), LowerError> {
        let scene = self.m.scene_ix(scene);
        // The trail ends here, inside the loop: F1's saved base
        // comes back first, so the end's stores reach the owner.
        if self.item.is_some() {
            self.op(o, Op::LeaveFor);
        }
        let seamless = seamless.map(|s| ldh_ir::lir::Seamless { fade: s.fade });
        self.stop_trail(o, &[], true, |end| Term::GotoScene {
            scene,
            end,
            seamless,
        })
    }

    /// A script's `return`: the trail ends, after the races it is in (as
    /// at a `goto`) and the `suspend others` bodies it leaves.
    pub(crate) fn trail_return(&mut self, o: &Origin) -> Result<(), LowerError> {
        if !self.final_exits.is_empty() {
            return self.final_return(o);
        }
        if self.item.is_some() {
            return Err(self.unsupported("a `return` in a script's `for` body", o));
        }
        let left: Vec<usize> = self.suspends.iter().rev().map(|&(site, _)| site).collect();
        self.stop_trail(o, &left, false, Term::End)
    }

    /// Stops the trail with `term` of the end action of the code around
    /// every race it is in: those races are left first (a stop ends every
    /// race it is in: ldh-interp race.rs ▸ race_turn; their later
    /// branches, whose records come after this one in the walk, do not
    /// run this tick), then the suspend sites `left` end, and the term
    /// runs at the outermost race's parent's turn.
    fn stop_trail(
        &mut self,
        o: &Origin,
        left: &[usize],
        stop: bool,
        term: impl FnOnce(EndAction) -> Term,
    ) -> Result<(), LowerError> {
        let (trail, end) = match self.in_race.first() {
            Some(r) => (r.parent, r.end),
            None => (self.cur_trail, self.end),
        };
        self.leave_races(o, 0, stop)?;
        for &site in left {
            self.op(o, Op::SuspendClear(site));
        }
        let back = self.cur_trail;
        self.rejoin_to(o, trail)?;
        self.finish(o, term(end));
        self.cur_trail = back;
        Ok(())
    }
}
