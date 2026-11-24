//! A `race`'s or `par`'s `finally` (04 ▸ 4; ldh-interp race.rs), and the
//! exits that leave such a statement (patterns.md Errata 179). Each one
//! with a `finally`, and every `par`, keeps a byte where its owner keeps
//! state across waits (repeats.rs ▸ Counters, keyed by the statement's
//! origin): set at the fork (a `race` to 1, a `par` to its branch count,
//! taken down as each branch ends) and 0 once the statement is over. A
//! `finally` clears the byte as it runs, so it runs once whichever of
//! these comes first:
//!
//! - the statement's end, at its join: the losers' nested `finally`
//!   bodies, then its own (race.rs ▸ race_turn);
//! - a `break`, `continue` or `return` out of it, or a `goto` or own
//!   `kill` inside it: every statement left, innermost first, at the
//!   exit (race.rs ▸ abort);
//! - phase 5's abort of the trail, when a kill frees its slot or a scene
//!   change ends its scene: each trail's abort entry (trail_code.rs),
//!   which tests every such statement's byte in the order an abort pops
//!   them (lifecycle.rs ▸ abort_trails).
//!
//! The body is lowered at each of those places, its locals bound to their
//! owner's storage: a `finally` reads only locals bound before its
//! statement, which waits, so trail_frames.rs keeps each one it reads.
//! The clause is the statement's, not a block's: a general `finally`
//! (leaf `VCOSu8`) would take the same byte and the same three places.

use std::collections::HashMap;

use ldh_ir::ast::{self, Clause, Origin, PatternKind, StmtKind};
use ldh_ir::lir::{Cond, EndAction, Op, Operand, Term};

use crate::LowerError;
use crate::code::Lower;

/// One `race` or `par` with a `finally`: its byte and its body.
#[derive(Clone, Debug)]
pub(crate) struct Final {
    pub origin: Origin,
    /// None for a statement inside a `finally`, which never waits, so
    /// its `finally` runs once without one (finally_stmts.rs).
    pub flag: Option<Operand>,
    pub body: ast::Block,
    /// Whether its statement is inside an `allow tear` block (tear.rs):
    /// its body is opted in wherever it runs.
    pub tear: bool,
    /// The `await`s that reach its statement, when it is in a task: its
    /// body names that call site's frame wherever it runs (tasks.rs).
    pub task_path: crate::frames::TaskPath,
}

/// A `race` or `par` whose branches are being lowered.
#[derive(Clone, Debug)]
pub(crate) struct RaceScope {
    /// How many loops enclosed it.
    pub loops: usize,
    /// Every record of its branches and of the races nested in them.
    pub nested: Vec<usize>,
    /// The trail running the code around it.
    pub parent: usize,
    /// Its later branches' trails.
    pub branches: Vec<usize>,
    /// The end action of the code around it.
    pub end: EndAction,
    /// The `finally` statements nested in its branches, in abort order.
    pub finals: Vec<Final>,
    /// Its own byte and `finally`, if it has one.
    pub own: Option<Final>,
    /// The suspend sites in its branches, which its end and every exit
    /// out of it clear (branch_sites.rs).
    pub sites: Vec<usize>,
}

/// The locals each `race` or `par` with a `finally` in `block` sees, by
/// the statement's origin: every binder in scope at it, as (slot,
/// origin), the later of two of one slot last.
pub(crate) fn scopes(block: &ast::Block) -> HashMap<Origin, Vec<(u32, Origin)>> {
    let mut out = HashMap::new();
    let mut scope = Vec::new();
    scope_block(block, &mut scope, &mut out);
    out
}

fn pattern_binders(p: &ast::Pattern, scope: &mut Vec<(u32, Origin)>) {
    match &p.kind {
        PatternKind::Bind(b) => scope.push((b.slot.0, b.origin)),
        PatternKind::Tuple(ps) | PatternKind::Variant { fields: ps, .. } => {
            for q in ps {
                pattern_binders(q, scope);
            }
        }
        _ => {}
    }
}

fn clause_binders(clauses: &[Clause], scope: &mut Vec<(u32, Origin)>) {
    for c in clauses {
        if let Clause::Let { pattern, .. } = c {
            pattern_binders(pattern, scope);
        }
    }
}

fn scope_block(
    block: &ast::Block,
    scope: &mut Vec<(u32, Origin)>,
    out: &mut HashMap<Origin, Vec<(u32, Origin)>>,
) {
    let len = scope.len();
    for s in block {
        scope_stmt(s, scope, out);
    }
    scope.truncate(len);
}

fn scope_stmt(
    s: &ast::Stmt,
    scope: &mut Vec<(u32, Origin)>,
    out: &mut HashMap<Origin, Vec<(u32, Origin)>>,
) {
    match &s.kind {
        StmtKind::Let { binder, .. } => scope.push((binder.slot.0, binder.origin)),
        StmtKind::Destructure { bindings } => {
            scope.extend(bindings.iter().map(|(b, _)| (b.slot.0, b.origin)));
        }
        StmtKind::If {
            clauses,
            then,
            otherwise,
        } => {
            let len = scope.len();
            clause_binders(clauses, scope);
            scope_block(then, scope, out);
            scope.truncate(len);
            if let Some(b) = otherwise {
                scope_block(b, scope, out);
            }
        }
        StmtKind::Guard { clauses, otherwise } => {
            scope_block(otherwise, scope, out);
            clause_binders(clauses, scope);
        }
        StmtKind::Match { arms, .. } => {
            for a in arms {
                let len = scope.len();
                pattern_binders(&a.pattern, scope);
                scope_block(&a.body, scope, out);
                scope.truncate(len);
            }
        }
        StmtKind::For { source, body } => {
            let len = scope.len();
            if let ast::ForSource::Range { binder, .. } = source {
                scope.push((binder.slot.0, binder.origin));
            }
            scope_block(body, scope, out);
            scope.truncate(len);
        }
        StmtKind::Race { branches, finally } | StmtKind::Par { branches, finally } => {
            if finally.is_some() {
                out.insert(s.origin, scope.clone());
            }
            for b in branches {
                scope_block(b, scope, out);
            }
        }
        _ => {
            for b in crate::races::inner_blocks(s) {
                scope_block(b, scope, out);
            }
        }
    }
}

/// The name of a statement a `finally` may not hold here, if `body` holds
/// one: what would wait, enter handlers or stop the trail (D-FINALLY-EFFECT
/// refuses each; a `cut` waits).
pub(crate) fn refused_in_finally(body: &ast::Block) -> Option<&'static str> {
    let mut found = None;
    crate::statics::visit(body, &mut |s| {
        if found.is_some() {
            return;
        }
        found = match &s.kind {
            StmtKind::Emit { .. } => Some("an `emit` in a `finally`"),
            StmtKind::Cut { .. } => Some("a `cut` in a `finally`"),
            StmtKind::Await(_) | StmtKind::Wait(_) => Some("a wait in a `finally`"),
            StmtKind::Goto { .. } | StmtKind::Kill(_) => Some("a `goto` or `kill` in a `finally`"),
            _ => None,
        };
    });
    found
}

impl Lower<'_> {
    /// The `finally` of the statement `s`, its byte the owner's.
    pub(crate) fn final_of(&self, s: &ast::Stmt) -> Result<Option<Final>, LowerError> {
        let (StmtKind::Race { finally, .. } | StmtKind::Par { finally, .. }) = &s.kind else {
            return Ok(None);
        };
        let Some(body) = finally else {
            return Ok(None);
        };
        if let Some(what) = refused_in_finally(body) {
            return Err(self.unsupported(what, &s.origin));
        }
        Ok(Some(Final {
            origin: s.origin,
            flag: Some(self.repeat_counter(&s.origin)?),
            body: body.clone(),
            tear: self.tear.depth > 0,
            task_path: self.task_path.clone(),
        }))
    }

    /// The `finally` of each `race` and `par` in `blocks` (not in a
    /// `finally`, which may not wait), in the order an abort of all of
    /// them runs their bodies: each one's branches' (in textual order),
    /// then its own (ldh-interp race.rs ▸ abort_frames); through an
    /// `await`, the task's, whose frames are on the trail's stack there.
    pub(crate) fn nested_finals<'b>(
        &mut self,
        blocks: impl IntoIterator<Item = &'b ast::Block>,
    ) -> Result<Vec<Final>, LowerError> {
        let mut out = Vec::new();
        for b in blocks {
            self.walk_finals(b, &mut out)?;
        }
        Ok(out)
    }

    fn walk_finals(&mut self, block: &ast::Block, out: &mut Vec<Final>) -> Result<(), LowerError> {
        for s in block {
            match &s.kind {
                StmtKind::Race { branches, .. } | StmtKind::Par { branches, .. } => {
                    for b in branches {
                        self.walk_finals(b, out)?;
                    }
                    // A shared body's statements are walked at each of
                    // its sites (shares.rs): the first place is the one
                    // inside every statement around any of them.
                    let fresh: Vec<Final> = (self.final_of(s)?.into_iter())
                        .filter(|f| {
                            !out.iter()
                                .any(|g| g.origin == f.origin && g.task_path == f.task_path)
                        })
                        .collect();
                    out.extend(fresh);
                }
                _ if let Some(call) = crate::tasks::awaited_task(s) => {
                    let ast::Callee::Task(id) = call.callee else {
                        continue;
                    };
                    let mut path = self.task_path.clone();
                    path.push(s.origin);
                    let path = self.m.canon.of(&path);
                    // A site with no frame is refused where it is lowered.
                    let Some(Ok(frame)) = self.statics.task_frames.get(&path) else {
                        continue;
                    };
                    let body = &self.m.p.callables[id.index()].body.block;
                    let was = std::mem::replace(&mut self.task_path, path);
                    self.tasks.push(frame.clone());
                    let r = self.walk_finals(body, out);
                    self.tasks.pop();
                    self.task_path = was;
                    r?;
                }
                _ => {
                    for b in crate::races::inner_blocks(s) {
                        self.walk_finals(b, out)?;
                    }
                }
            }
        }
        Ok(())
    }

    /// The frames of the tasks the `await`s `path` reach, outermost first.
    pub(crate) fn frames_of(
        &self,
        path: &crate::frames::TaskPath,
    ) -> Result<Vec<crate::frames::Frame>, LowerError> {
        (1..=path.len())
            .map(|n| match self.statics.task_frames.get(&path[..n]) {
                Some(Ok(f)) => Ok(f.clone()),
                _ => Err(LowerError::Internal(
                    "a `finally` in a task with no frame".into(),
                )),
            })
            .collect()
    }

    /// Runs `f`'s body, clearing its byte first; when `test`, only if its
    /// byte is set. Its locals are its statement's, from their storage.
    pub(crate) fn run_final(
        &mut self,
        o: &Origin,
        f: &Final,
        test: bool,
    ) -> Result<(), LowerError> {
        let next = match (&f.flag, test) {
            (Some(flag), true) => {
                let (run, next) = (self.new_block(o), self.new_block(o));
                self.finish(
                    o,
                    Term::If {
                        cond: Cond::Truthy(flag.clone()),
                        then: run,
                        otherwise: next,
                    },
                );
                self.enter(run);
                Some(next)
            }
            (None, true) => {
                return Err(LowerError::Internal(format!(
                    "{}: a byte-less `finally` tested",
                    self.m.at(o)
                )));
            }
            (_, false) => None,
        };
        if let Some(flag) = &f.flag {
            self.op(
                o,
                Op::Copy {
                    dst: flag.clone(),
                    src: Operand::Imm {
                        value: 0,
                        ty: flag.ty(),
                    },
                },
            );
        }
        let frames = self.frames_of(&f.task_path)?;
        let saved = (
            std::mem::take(&mut self.locals),
            std::mem::take(&mut self.local_parts),
            std::mem::take(&mut self.stored),
            std::mem::take(&mut self.dead),
            std::mem::take(&mut self.in_race),
        );
        // A task's `finally` reads its locals in its frame; a trail's,
        // those kept in its owner's storage.
        let tasks = (
            std::mem::replace(&mut self.tasks, frames),
            std::mem::replace(&mut self.task_path, f.task_path.clone()),
        );
        // A task's `finally` numbers its locals from 0 again, as its body
        // does (tasks.rs): the awaiting code's names are not its own.
        let names = (!self.tasks.is_empty()).then(|| self.mask_names());
        if self.tasks.is_empty() {
            let visible = self
                .final_scopes
                .get(&f.origin)
                .cloned()
                .unwrap_or_default();
            self.bind_visible(&visible);
        }
        let exit = self.new_block(o);
        self.final_exits.push(exit);
        let depth = std::mem::replace(&mut self.tear.depth, u32::from(f.tear));
        // The body is its own run, begun with the slot already killed where
        // the trail stops: a spawn left pending by the statement it ends
        // is no stop in it (ldh-interp exec.rs ▸ run).
        let spawned_in = self.take_pending_stops();
        let out = self.block(&f.body);
        self.restore_pending_stops(spawned_in);
        self.tear.depth = depth;
        self.final_exits.pop();
        if let Some(names) = names {
            self.restore_names(names);
        }
        (self.tasks, self.task_path) = tasks;
        (
            self.locals,
            self.local_parts,
            self.stored,
            self.dead,
            self.in_race,
        ) = saved;
        out?;
        if self.reached() {
            self.finish(o, Term::Goto(exit));
        }
        self.enter(exit);
        if let Some(next) = next {
            if self.reached() {
                self.finish(o, Term::Goto(next));
            }
            self.enter(next);
        }
        Ok(())
    }

    /// Binds each of `visible` kept in its owner's storage.
    fn bind_visible(&mut self, visible: &[(u32, Origin)]) {
        for (slot, origin) in visible {
            let Some(l) = self.statics.repeats(self.owner).locals.get(origin) else {
                continue;
            };
            let Some(lv) = crate::composite::leaves(self.m.p, &l.ty, self.m.refs) else {
                continue;
            };
            let cells = lv
                .iter()
                .map(|x| Operand::Base {
                    offset: l.offset + x.rel,
                    ty: x.ty,
                })
                .collect();
            let ty = l.ty.clone();
            self.bind_trail_local(*slot, &ty, cells);
        }
    }

    /// Leaves the statements `in_race[from..]`, innermost first: each
    /// one's records nulled, then the `finally` bodies of the statements
    /// nested in its branches that have not ended, then its own (04 ▸ 4,
    /// Revision 48). An exit the trail goes on from (`break`, `continue`,
    /// `return`) ends its branches' suspensions here; a `stop` (an own
    /// `kill`, a `goto`) leaves them to phase 5, as the interpreter's
    /// race end commits no left suspension when its trail stopped
    /// (race.rs ▸ race_end; review rv174 F1).
    pub(crate) fn leave_races(
        &mut self,
        o: &Origin,
        from: usize,
        stop: bool,
    ) -> Result<(), LowerError> {
        let left: Vec<RaceScope> = self.in_race[from..].iter().rev().cloned().collect();
        for r in left {
            if !r.nested.is_empty() {
                self.op(
                    o,
                    Op::Abort {
                        trails: r.nested.clone(),
                    },
                );
            }
            if !stop {
                self.clear_branch_sites(o, &r.sites);
            }
            for f in &r.finals {
                self.run_final(o, f, true)?;
            }
            if let Some(f) = &r.own {
                self.run_final(o, f, false)?;
            }
        }
        Ok(())
    }

    /// Ends the current block so the code after it runs at the turn of
    /// `trail`, the parent of a statement being left: from a later branch,
    /// a [`Term::Rejoin`] to its statement's parent, then from there to
    /// that one's, until `trail` runs it (patterns.md Errata 179). The
    /// caller finishes the block left open and puts `cur_trail` back.
    pub(crate) fn rejoin_to(&mut self, o: &Origin, trail: usize) -> Result<(), LowerError> {
        let mut upto = self.in_race.len();
        while self.cur_trail != trail {
            let cur = self.cur_trail;
            let Some(i) = self.in_race[..upto]
                .iter()
                .rposition(|r| r.branches.contains(&cur))
            else {
                return Err(LowerError::Internal(format!(
                    "{}: trail {cur} is no branch on the way to trail {trail}",
                    self.m.at(o)
                )));
            };
            let parent = self.in_race[i].parent;
            self.cur_trail = parent;
            let b = self.new_block(o);
            self.finish(
                o,
                Term::Rejoin {
                    trail: parent,
                    join: b,
                },
            );
            self.enter(b);
            upto = i;
        }
        Ok(())
    }
}
