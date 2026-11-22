//! Task sharing (project/2026-11-22-task-sharing.md): a task is copied in
//! at each `await` (T18, tasks.rs), unless its copies on one trail repeat
//! past [`crate::Options::share_ops`]; then that (task, trail) pair's body
//! is lowered once on the trail, with one frame and one set of race
//! records, and each `await` of it there stores its arguments and its
//! return index in the frame and jumps in (tasks.rs ▸ await_shared). Its
//! exit tests the index and goes back to the site's continuation.
//!
//! Which pairs share is found by lowering: the first pass shares none
//! (exactly the copying lowering), measuring each pair's sites and one
//! copy's ops and blocks; each pass after shares the pairs that crossed,
//! and the passes end when one adds none (program.rs). A program no pair
//! of which crosses is lowered once, as without sharing.
//!
//! The model walks a shared pair's body once, at its first site in walk
//! order (its canonical path, races.rs ▸ branch_trails), so its race
//! records sit where its first copy's would, and every later site maps to
//! that path: its frame, its races and its `finally` bodies are the first
//! site's wherever they are named (frames.rs, finals.rs). Every race
//! around a later site lists the body's records too, so its win nulls
//! them.

use std::collections::{HashMap, HashSet};

use ldh_ir::ast::{self, StmtKind};
use ldh_ir::lir::ScriptOwner;

use crate::frames::TaskPath;
use crate::model::Model;

/// An owner, hashable (LIR's [`ScriptOwner`] is not).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) enum Owner {
    Kind(usize),
    Scene(usize),
}

impl From<ScriptOwner> for Owner {
    fn from(o: ScriptOwner) -> Self {
        match o {
            ScriptOwner::Kind(k) => Owner::Kind(k),
            ScriptOwner::Scene(s) => Owner::Scene(s),
        }
    }
}

/// A task awaited on one of an owner's trails: what shares or not.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Pair {
    pub owner: Owner,
    /// The awaiting trail, an index in the owner's trails: always a
    /// script's own trail, since a `race` branch after the first that
    /// awaits is refused (races.rs ▸ branch).
    pub trail: usize,
    pub task: usize,
}

/// The pairs a lowering shares.
pub(crate) type Shares = HashSet<Pair>;

/// What a lowering met of one copied pair.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Measure {
    /// Its copies: each `await` of it the code lowering met on the trail,
    /// through copied tasks' bodies.
    pub sites: usize,
    /// The most ops and blocks one copy of its body put in the lowering.
    pub size: usize,
    /// Whether some copy was inside an `allow tear` block, and some
    /// outside (tear.rs): a body lowered once opts in at all or none.
    pub tear_in: bool,
    pub tear_out: bool,
}

/// What each pass measured, by pair.
pub(crate) type Measured = HashMap<Pair, Measure>;

/// The model's view of the shared pairs, built as it walks the trails.
#[derive(Clone, Debug, Default)]
pub(crate) struct Canon {
    /// Every site of a shared pair, by its path, to its pair's canonical
    /// path (the first site's, which maps to itself).
    pub sites: HashMap<TaskPath, TaskPath>,
    /// Each shared pair's canonical path, and the records of its body's
    /// races and of every race its body reaches through other shared
    /// bodies: what a race around one of its later sites also nulls.
    pub pairs: HashMap<Pair, (TaskPath, Vec<usize>)>,
}

impl Canon {
    /// The path a site's frame, races and `finally` bodies are keyed by.
    pub fn of(&self, path: &TaskPath) -> TaskPath {
        self.sites
            .get(path)
            .cloned()
            .unwrap_or_else(|| path.clone())
    }

    /// Whether `path` is a shared pair's canonical path.
    pub fn is_shared(&self, path: &TaskPath) -> bool {
        self.sites.get(path).is_some_and(|c| c == path)
    }
}

/// Whether task `id`'s body may be shared: none of the statements whose
/// lowering depends on the races around its site, through anything
/// lowered in it (§ Which tasks may share).
pub(crate) fn may_share(m: &Model<'_>, id: usize) -> bool {
    let mut ok = true;
    crate::reach::visit_reach(m, &m.p.callables[id].body.block, &mut |s| {
        ok &= !matches!(
            s.kind,
            StmtKind::Goto { .. }
                | StmtKind::Kill(_)
                | StmtKind::Emit { .. }
                | StmtKind::Spawn { .. }
                | StmtKind::Suspend { .. }
                | StmtKind::Cut { .. }
        );
    });
    ok
}

/// The pairs `measured` says cross `share_ops`, not shared yet.
pub(crate) fn crossing(
    m: &Model<'_>,
    measured: &Measured,
    shared: &Shares,
    share_ops: usize,
) -> Vec<Pair> {
    let mut out: Vec<Pair> = measured
        .iter()
        .filter(|(pair, n)| {
            n.sites >= 2
                && !(n.tear_in && n.tear_out)
                && n.size.saturating_mul(n.sites - 1) >= share_ops
                && !shared.contains(pair)
                && may_share(m, pair.task)
        })
        .map(|(pair, _)| *pair)
        .collect();
    out.sort();
    out
}

/// Whether task `from`'s body can await task `to`, through any chain of
/// awaits: a shared body is lowered only once every shared body that can
/// await it has been, so its exit knows every site.
pub(crate) fn reaches(p: &ast::Program, from: usize, to: usize) -> bool {
    let mut seen = HashSet::new();
    let mut work = vec![from];
    while let Some(t) = work.pop() {
        if !seen.insert(t) {
            continue;
        }
        let mut found = Vec::new();
        crate::statics::visit(&p.callables[t].body.block, &mut |s| {
            if let Some(call) = crate::tasks::awaited_task(s)
                && let ast::Callee::Task(id) = call.callee
            {
                found.push(id.index());
            }
        });
        if found.contains(&to) {
            return true;
        }
        work.extend(found);
    }
    false
}
