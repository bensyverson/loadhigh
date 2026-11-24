//! The model's walk of a trail's code for its `race` records (races.rs
//! ▸ RaceTrails): each race's later branches get records after their
//! parent's, in the order the interpreter's race turn runs them, an
//! awaited task's races at its site, and a shared pair's (shares.rs) once.

use ldh_ir::ast::{self, StmtKind};

use crate::LowerError;
use crate::model::{Model, TrailSrc};
use crate::races::{RaceTrails, inner_blocks};

/// One trail's walk for [`Model::branch_trails`]: its owner, the shared
/// pairs' canonical paths and records (shares.rs), and the records of
/// shared bodies walked elsewhere that a site in the code walked so far
/// reaches, which every race around that site also nulls.
pub(crate) struct TrailWalk<'c> {
    owner: crate::shares::Owner,
    canon: &'c mut crate::shares::Canon,
    extra: Vec<usize>,
}

impl<'c> TrailWalk<'c> {
    pub fn new(owner: crate::shares::Owner, canon: &'c mut crate::shares::Canon) -> Self {
        TrailWalk {
            owner,
            canon,
            extra: Vec::new(),
        }
    }
}

impl<'a> Model<'a> {
    /// Appends the trails of the `race`s in `block` (run by the trail
    /// `parent` of `out`, reached through the `await`s `path`) in walk
    /// order, and each race's trails to `races`. An awaited task's races
    /// are the awaiting trail's, as its body is lowered there (tasks.rs);
    /// a shared pair's (shares.rs) once, at its first site, which every
    /// later site maps to.
    pub(crate) fn branch_trails(
        &self,
        block: &'a ast::Block,
        parent: usize,
        path: &crate::frames::TaskPath,
        out: &mut Vec<TrailSrc<'a>>,
        races: &mut Vec<RaceTrails>,
        walk: &mut TrailWalk<'_>,
    ) -> Result<(), LowerError> {
        for s in block {
            if let Some(call) = crate::tasks::awaited_task(s)
                && let ast::Callee::Task(id) = call.callee
                && path.len() < crate::frames::TASK_DEPTH
            {
                let mut inner = path.clone();
                inner.push(s.origin);
                let body = &self.p.callables[id.index()].body.block;
                let pair = crate::shares::Pair {
                    owner: walk.owner,
                    trail: parent,
                    task: id.index(),
                };
                if !self.shares.contains(&pair) {
                    self.branch_trails(body, parent, &inner, out, races, walk)?;
                    continue;
                }
                if let Some((first, records)) = walk.canon.pairs.get(&pair) {
                    let (first, records) = (first.clone(), records.clone());
                    walk.canon.sites.insert(inner, first);
                    walk.extra.extend(records);
                    continue;
                }
                walk.canon.sites.insert(inner.clone(), inner.clone());
                let start = out.len();
                let outer = std::mem::take(&mut walk.extra);
                self.branch_trails(body, parent, &inner, out, races, walk)?;
                let reached = std::mem::replace(&mut walk.extra, outer);
                let mut records: Vec<usize> = (start..out.len()).collect();
                records.extend(reached.iter().copied());
                walk.extra.extend(reached);
                walk.canon.pairs.insert(pair, (inner, records));
                continue;
            }
            let (StmtKind::Race { branches, .. } | StmtKind::Par { branches, .. }) = &s.kind else {
                for b in inner_blocks(s) {
                    self.branch_trails(b, parent, path, out, races, walk)?;
                }
                continue;
            };
            let start = out.len();
            let outer = std::mem::take(&mut walk.extra);
            if let Some(first) = branches.first() {
                self.branch_trails(first, parent, path, out, races, walk)?;
            }
            let (_, line) = self.position(&s.origin);
            let mut ids = Vec::new();
            for (i, b) in branches.iter().enumerate().skip(1) {
                let id = out.len();
                ids.push(id);
                out.push(self.branch(s, b, format!("race@{line} branch {}", i + 1))?);
                self.branch_trails(b, id, path, out, races, walk)?;
            }
            let reached = std::mem::replace(&mut walk.extra, outer);
            let mut nested: Vec<usize> = (start..out.len()).collect();
            for &t in &reached {
                if !nested.contains(&t) {
                    nested.push(t);
                }
            }
            walk.extra.extend(reached);
            races.push(RaceTrails {
                at: (s.origin.file.0, s.origin.span.start),
                path: path.clone(),
                parent,
                branches: ids,
                nested,
            });
        }
        Ok(())
    }
}
