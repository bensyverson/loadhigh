//! What each scene can hold: the kinds its code can spawn, directly or
//! through any kind it spawns, each through every call it makes and
//! every default its code runs (a default a construction or call leaves
//! out, and a field written with none, which starts at its type's
//! defaults: review rv171 F1), and the kinds its map's legend spawns,
//! every map a `map LEVELS[i]` can choose included (question 810 (b)).
//! One computation for every reader: the lowering's slot groups (ldh-lower
//! slot_groups.rs) and its dead kinds (model.rs), and the checker's
//! W-KIND-NEVER-SPAWNED, D-SCENE-NOT-CURRENT, the sprite cycle's rules and
//! W-PARTS-SHARED, so a kind the checker warns of is one the lowering
//! leaves out.
//!
//! Each scene's, kind's, callable's and default's own code is summarized
//! once ([`Spawns::new`]); what a scene can hold is a closure over those
//! summaries, and whether any scene can hold a kind one closure over the
//! game (review rv171 F2), so neither re-reads a kind's code per scene.

use std::collections::{HashMap, HashSet};

use crate::ast::{
    self, AssetData, AssetId, ExprKind, KindId, Mutability, Name, PoolId, SceneId, SceneSetting,
    StmtKind,
};
use crate::reach::{expr_children, stmt_roots};

#[path = "spawns_build.rs"]
mod build;
use build::Summary;

/// Where a scene's spawn puts its actor.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Filled {
    /// A spawn naming no pool, or a legend entry with none: the kind's
    /// single slot.
    Single,
    /// A spawn into a declared pool, or a legend entry's pool.
    Pool(PoolId),
    /// A spawn of a kind into a pool parameter: the pool its caller passed.
    Param,
    /// A declared pool passed to a callee that spawns into that parameter
    /// (03 ▸ Pool parameters), a protocol's spawn among them (`spawn
    /// Projectile(…) in into`), which makes an actor of the pool's kind.
    Passed(PoolId),
}

/// One (kind, place) a scene can spawn into.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SceneSpawn {
    pub kind: KindId,
    pub filled: Filled,
    /// Whether some code's spawn fills it, not only a legend's.
    pub by_code: bool,
}

/// The maps `scene`'s `map` setting can show, and the index that chooses
/// among them at the scene's start: one named map and no index, or the
/// elements of a top-level `let` array of named maps and the index into
/// it. None for a scene with no `map`, or a value of another form: the
/// forms the lowering builds (ldh-lower scene_maps.rs refuses the rest).
pub fn map_options<'p>(
    p: &'p ast::Program,
    scene: &'p ast::SceneDecl,
) -> Option<(Vec<AssetId>, Option<&'p ast::Expr>)> {
    options(p, scene, false)
}

/// [`map_options`], and with `follow` a `let` handle read as the map it
/// holds (`let L = two` then `map L`, an array's element likewise).
fn options<'p>(
    p: &'p ast::Program,
    scene: &'p ast::SceneDecl,
    follow: bool,
) -> Option<(Vec<AssetId>, Option<&'p ast::Expr>)> {
    let e = scene.settings.iter().find_map(|s| match s {
        SceneSetting::Map(e) => Some(e),
        _ => None,
    })?;
    let asset = |e: &ast::Expr| map_named(p, e, follow);
    match &e.kind {
        ExprKind::Index { base, index } => {
            let ExprKind::Name(Name::Global(g)) = base.kind else {
                return None;
            };
            let d = &p.globals[g.index()];
            if d.mutability != Mutability::Let {
                return None;
            }
            let ExprKind::Array(items) = &d.value.as_ref()?.kind else {
                return None;
            };
            let maps = items.iter().map(asset).collect::<Option<Vec<_>>>()?;
            Some((maps, Some(index.as_ref())))
        }
        _ => Some((vec![asset(e)?], None)),
    }
}

/// The map asset `e` names: its name, and with `follow` the `let` it
/// names, through any chain of them.
fn map_named<'a>(p: &'a ast::Program, mut e: &'a ast::Expr, follow: bool) -> Option<AssetId> {
    // A `let` chain is acyclic (a cycle is D-CONST-CYCLE), but this reads
    // refused programs' trees too: bounded by the globals.
    for _ in 0..=p.globals.len() {
        match &e.kind {
            ExprKind::Name(Name::Asset(a)) => return Some(*a),
            ExprKind::Name(Name::Global(g)) if follow => {
                let d = p.globals.get(g.index())?;
                if d.mutability != Mutability::Let {
                    return None;
                }
                e = d.value.as_ref()?;
            }
            _ => return None,
        }
    }
    None
}

/// The (kind, pool) of every legend entry of every map `scene` can show:
/// those [`map_options`] reads, and a `let` handle's map.
pub fn legend_spawns(p: &ast::Program, scene: &ast::SceneDecl) -> Vec<(KindId, Option<PoolId>)> {
    options(p, scene, true)
        .map(|(maps, _)| maps)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|a| match &p.assets.get(a.index())?.data {
            AssetData::Map(d) => Some(d),
            _ => None,
        })
        .flat_map(|d| d.spawns.iter().map(|s| (s.kind, s.pool)))
        .collect()
}

/// Every unit's summary, computed once, so that what a scene can hold is
/// a closure over summaries: each kind's and callee's code is read once
/// for the program, not once per scene that reaches it (review rv171 F2).
pub struct Spawns<'p> {
    p: &'p ast::Program,
    summaries: Vec<Summary>,
}

impl<'p> Spawns<'p> {
    /// Summarizes every scene, kind and callable of `p`, and every default
    /// their code can run.
    pub fn new(p: &'p ast::Program) -> Self {
        Spawns {
            p,
            summaries: build::summaries(p),
        }
    }

    /// Every (kind, place) scene `scene` can spawn into: its legend's, then
    /// every spawn its own code and the code of every kind it can hold can
    /// make, through every call and every default that code runs.
    pub fn scene(&self, scene: SceneId) -> Vec<SceneSpawn> {
        let legends = legend_spawns(self.p, &self.p.scenes[scene.index()]);
        let mut c = Closure::default();
        for (kind, pool) in legends {
            let filled = pool.map_or(Filled::Single, Filled::Pool);
            c.add(kind, filled, false);
            c.stack.push(self.kind_unit(kind));
        }
        c.stack.push(scene.index());
        self.close(&mut c);
        c.out
    }

    /// By kind: whether some scene can hold an actor of it. One closure
    /// over the whole game: the kinds any scene can hold are those reached
    /// from every scene's start, code and legend at once.
    pub fn live_kinds(&self) -> Vec<bool> {
        let mut c = Closure::default();
        for (i, scene) in self.p.scenes.iter().enumerate() {
            for (kind, _) in legend_spawns(self.p, scene) {
                c.add(kind, Filled::Single, false);
                c.stack.push(self.kind_unit(kind));
            }
            c.stack.push(i);
        }
        self.close(&mut c);
        let mut live = vec![false; self.p.kinds.len()];
        for s in &c.out {
            live[s.kind.index()] = true;
        }
        live
    }

    fn kind_unit(&self, kind: KindId) -> usize {
        self.p.scenes.len() + kind.index()
    }

    fn close(&self, c: &mut Closure) {
        while let Some(u) = c.stack.pop() {
            if !c.seen.insert(u) {
                continue;
            }
            let s = &self.summaries[u];
            for &(kind, filled) in &s.spawns {
                c.add(kind, filled, true);
                c.stack.push(self.kind_unit(kind));
            }
            c.stack.extend(&s.runs);
        }
    }
}

/// One closure's state: the units still to read and those read, and what
/// it has found.
#[derive(Default)]
struct Closure {
    stack: Vec<usize>,
    seen: HashSet<usize>,
    out: Vec<SceneSpawn>,
    found: HashMap<(KindId, Filled), usize>,
}

impl Closure {
    fn add(&mut self, kind: KindId, filled: Filled, by_code: bool) {
        match self.found.get(&(kind, filled)) {
            Some(&i) => self.out[i].by_code |= by_code,
            None => {
                self.found.insert((kind, filled), self.out.len());
                self.out.push(SceneSpawn {
                    kind,
                    filled,
                    by_code,
                });
            }
        }
    }
}

/// Every (kind, place) scene `scene` can spawn into ([`Spawns::scene`]).
pub fn scene_spawns(p: &ast::Program, scene: SceneId) -> Vec<SceneSpawn> {
    Spawns::new(p).scene(scene)
}

/// By kind: whether some scene can hold an actor of it
/// ([`Spawns::live_kinds`]).
pub fn spawnable_kinds(p: &ast::Program) -> Vec<bool> {
    Spawns::new(p).live_kinds()
}

/// The spawn statement `s` makes itself, and every spawn among its own
/// expressions (a `let`'s, an `if let`'s or a `guard let`'s value).
pub fn spawns_of<'p>(s: &'p ast::Stmt, f: &mut dyn FnMut(&'p ast::Spawn)) {
    if let StmtKind::Spawn { spawn, .. } = &s.kind {
        f(spawn);
    }
    for x in stmt_roots(s) {
        exprs_spawns(x, f);
    }
}

fn exprs_spawns<'p>(e: &'p ast::Expr, f: &mut dyn FnMut(&'p ast::Spawn)) {
    if let ExprKind::Spawn(sp) = &e.kind {
        f(sp);
    }
    for x in expr_children(e) {
        exprs_spawns(x, f);
    }
}

/// Every call `s` makes among its own expressions, and its own call.
fn calls_of<'p>(s: &'p ast::Stmt, f: &mut dyn FnMut(&'p ast::Call)) {
    match &s.kind {
        StmtKind::Call(c) | StmtKind::Await(ast::Wait::Task(c)) => f(c),
        _ => {}
    }
    for x in stmt_roots(s) {
        exprs_calls(x, f);
    }
}

fn exprs_calls<'p>(e: &'p ast::Expr, f: &mut dyn FnMut(&'p ast::Call)) {
    match &e.kind {
        ExprKind::Call(c) | ExprKind::ChainCall(c) => f(c),
        ExprKind::Await(w) => {
            if let ast::Wait::Task(c) = &**w {
                f(c);
            }
        }
        _ => {}
    }
    for x in expr_children(e) {
        exprs_calls(x, f);
    }
}
