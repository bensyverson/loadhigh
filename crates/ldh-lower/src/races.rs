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

use ldh_check::Waits;
use ldh_ir::ast::{self, Origin, StmtKind, WaitFor};
use ldh_ir::lir::{EndAction, Op, Term, Trigger};

use crate::LowerError;
use crate::code::{Lower, Turn};
use crate::model::{Model, TrailSrc};
use crate::waits::first_waits;

/// One `race`'s trails, as indexes in its owner's trails.
#[derive(Clone, Debug)]
pub(crate) struct RaceTrails {
    /// The `race` statement's file and start.
    pub at: (u32, u32),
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
        StmtKind::Race { branches, .. } => blocks(&branches.iter().take(1).collect::<Vec<_>>())?,
        // `par` is refused by name; its whole fact stands.
        StmtKind::Par { branches, finally } => {
            let mut bs: Vec<&ast::Block> = branches.iter().collect();
            bs.extend(finally.iter());
            blocks(&bs)?
        }
        StmtKind::Spawn {
            otherwise: Some(b), ..
        } => blocks(&[b])?,
        _ => Waits::Never,
    })
}

/// The blocks a statement holds that run on its own trail, a `race`'s
/// later branches aside.
fn inner_blocks(s: &ast::Stmt) -> Vec<&ast::Block> {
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
    /// `parent` of `out`) in walk order, and each race's trails to
    /// `races`.
    pub(crate) fn branch_trails(
        &self,
        block: &'a ast::Block,
        parent: usize,
        out: &mut Vec<TrailSrc<'a>>,
        races: &mut Vec<RaceTrails>,
    ) -> Result<(), LowerError> {
        for s in block {
            let StmtKind::Race { branches, .. } = &s.kind else {
                for b in inner_blocks(s) {
                    self.branch_trails(b, parent, out, races)?;
                }
                continue;
            };
            let start = out.len();
            if let Some(first) = branches.first() {
                self.branch_trails(first, parent, out, races)?;
            }
            let (_, line) = self.position(&s.origin);
            let mut ids = Vec::new();
            for (i, b) in branches.iter().enumerate().skip(1) {
                let id = out.len();
                ids.push(id);
                out.push(self.branch(s, b, format!("race@{line} branch {}", i + 1))?);
                self.branch_trails(b, id, out, races)?;
            }
            races.push(RaceTrails {
                at: (s.origin.file.0, s.origin.span.start),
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
            first: first_waits(block),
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

    /// The trails of the `race` at `o` in `owner`'s code.
    pub(crate) fn race_at(
        &self,
        owner: ldh_ir::lir::ScriptOwner,
        o: &Origin,
    ) -> Option<&RaceTrails> {
        self.races
            .iter()
            .find(|(w, r)| *w == owner && r.at == (o.file.0, o.span.start))
            .map(|(_, r)| r)
    }
}

impl Lower<'_> {
    /// T12, the branches, and T13 at each branch's end.
    pub(crate) fn race_stmt(
        &mut self,
        o: &Origin,
        branches: &[ast::Block],
        finally: Option<&ast::Block>,
    ) -> Result<(), LowerError> {
        if finally.is_some() {
            return Err(self.unsupported("a `race` with `finally`", o));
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
        let Some(trails) = self.m.race_at(self.owner, o).cloned() else {
            return Err(LowerError::Internal(format!(
                "{}: a `race` with no trails",
                self.m.at(o)
            )));
        };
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
        self.in_race.push((self.loops.len(), trails.nested.clone()));
        // The first branch runs on at once, on the parent trail.
        let mut out = self.block(&branches[0]);
        if out.is_ok() && self.is_open() {
            self.op(
                o,
                Op::Abort {
                    trails: trails.nested.clone(),
                },
            );
            self.finish(o, Term::Goto(join));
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
            if out.is_ok() && self.is_open() {
                // Not the parent's record: Rejoin stores the join there,
                // zeroing the timer a first branch's `wait N` may count.
                self.op(
                    o,
                    Op::Abort {
                        trails: trails.nested.clone(),
                    },
                );
                self.finish(
                    o,
                    Term::Rejoin {
                        trail: parent,
                        join,
                    },
                );
            }
        }
        self.in_race.pop();
        self.cur_trail = parent;
        self.end = end;
        out?;
        // The join runs at the parent's turn: the first branch's, or the
        // walk's return to it after a later branch won.
        self.enter(join);
        self.waited(false);
        self.turn = Turn::OWN;
        Ok(())
    }

    /// `goto` (T15): the trail ends here, after the races it is in; a
    /// `seamless` one carries its fade (seamless.rs).
    pub(crate) fn goto_stmt(
        &mut self,
        o: &Origin,
        scene: ast::SceneId,
        seamless: Option<ast::Seamless>,
    ) {
        let scene = self.m.scene_ix(scene);
        // The trail ends here, inside the loop: F1's saved base
        // comes back first, so the end's stores reach the owner.
        if self.item.is_some() {
            self.op(o, Op::LeaveFor);
        }
        // A stop ends every race it is in (ldh-interp race.rs ▸
        // race_turn): their later branches, whose records come
        // after this one in the walk, do not run this tick.
        let races: Vec<usize> = self
            .in_race
            .iter()
            .flat_map(|(_, t)| t.iter().copied())
            .collect();
        if !races.is_empty() {
            self.op(o, Op::Abort { trails: races });
        }
        self.finish(
            o,
            Term::GotoScene {
                scene,
                end: self.end,
                seamless: seamless.map(|s| ldh_ir::lir::Seamless { fade: s.fade }),
            },
        );
    }
}
