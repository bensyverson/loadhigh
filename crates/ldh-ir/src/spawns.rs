//! What each scene can hold: the kinds its code can spawn, directly or
//! through any kind it spawns, each through every call it makes
//! ([`crate::reach`]), and the kinds its map's legend spawns (question 810
//! (b)). One computation for both readers: the lowering's slot groups
//! (ldh-lower slot_groups.rs) and the checker's W-KIND-NEVER-SPAWNED, so
//! a kind the checker warns of is one the lowering leaves out.

use std::collections::HashMap;

use crate::ast::{
    self, Arg, AssetData, AssetId, CallableId, Callee, ExprKind, KindId, Mutability, Name, ParamIx,
    PoolId, SceneId, SceneSetting, SpawnTarget, Spawned, StmtKind,
};
use crate::reach::{Reach, expr_children, stmt_roots};

/// Where a scene's spawn puts its actor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
/// it. None for a scene with no `map`, or a value of another form.
pub fn map_options<'p>(
    p: &'p ast::Program,
    scene: &'p ast::SceneDecl,
) -> Option<(Vec<AssetId>, Option<&'p ast::Expr>)> {
    let e = scene.settings.iter().find_map(|s| match s {
        SceneSetting::Map(e) => Some(e),
        _ => None,
    })?;
    match &e.kind {
        ExprKind::Name(Name::Asset(a)) => Some((vec![*a], None)),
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
            let maps = items
                .iter()
                .map(|i| match i.kind {
                    ExprKind::Name(Name::Asset(a)) => Some(a),
                    _ => None,
                })
                .collect::<Option<Vec<_>>>()?;
            Some((maps, Some(index.as_ref())))
        }
        _ => None,
    }
}

/// The (kind, pool) of every legend entry of every map `scene` can show.
pub fn legend_spawns(p: &ast::Program, scene: &ast::SceneDecl) -> Vec<(KindId, Option<PoolId>)> {
    map_options(p, scene)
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

/// A piece of an owner's code the walk reads.
enum Work<'p> {
    Block(&'p ast::Block),
    /// A field's default, run as its actor is spawned or its scene starts.
    Expr(&'p ast::Expr),
}

/// An owner's code: its fields' defaults, each handler's body, then its
/// script.
fn owner_work<'p>(
    handlers: &'p [ast::Handler],
    script: &'p ast::Body,
    defaults: impl Iterator<Item = &'p ast::Expr>,
) -> Vec<Work<'p>> {
    defaults
        .map(Work::Expr)
        .chain(handlers.iter().map(|h| Work::Block(&h.body.block)))
        .chain(std::iter::once(Work::Block(&script.block)))
        .collect()
}

/// The (kind, place) a spawn of a kind fills; none for a protocol's,
/// whose kind is the passed pool's ([`Filled::Passed`]).
fn kind_spawn(sp: &ast::Spawn) -> Option<(KindId, Filled)> {
    let Spawned::Kind(k) = sp.kind else {
        return None;
    };
    let filled = match sp.into {
        SpawnTarget::Single => Filled::Single,
        SpawnTarget::Pool(pool) => Filled::Pool(pool),
        SpawnTarget::Param(_) => Filled::Param,
    };
    Some((k, filled))
}

/// Every (kind, place) scene `scene` can spawn into: its legend's, then
/// every spawn its own code and the code of every kind it can hold can
/// make, through every call (each callee's body entered once per scene).
pub fn scene_spawns(p: &ast::Program, scene: SceneId) -> Vec<SceneSpawn> {
    let mut walk = SceneWalk {
        p,
        out: Vec::new(),
        params: HashMap::new(),
    };
    walk.run(&p.scenes[scene.index()]);
    walk.out
}

/// By kind: whether some scene can hold an actor of it.
pub fn spawnable_kinds(p: &ast::Program) -> Vec<bool> {
    let mut live = vec![false; p.kinds.len()];
    let mut walk = SceneWalk {
        p,
        out: Vec::new(),
        params: HashMap::new(),
    };
    for scene in &p.scenes {
        walk.out.clear();
        walk.run(scene);
        for s in &walk.out {
            live[s.kind.index()] = true;
        }
    }
    live
}

struct SceneWalk<'p> {
    p: &'p ast::Program,
    out: Vec<SceneSpawn>,
    /// By (callable, parameter): whether the callable spawns into that
    /// pool parameter, directly or by passing it on.
    params: HashMap<(CallableId, ParamIx), bool>,
}

impl<'p> SceneWalk<'p> {
    fn run(&mut self, scene: &'p ast::SceneDecl) {
        let p = self.p;
        let never = |_: &ast::CallableDecl| false;
        let mut reach = Reach::new(p, &never);
        let mut work: Vec<Work<'p>> = owner_work(
            &scene.handlers,
            &scene.script,
            scene.fields.iter().filter_map(|f| f.default.as_ref()),
        );
        let mut walked = vec![false; p.kinds.len()];
        for (kind, pool) in legend_spawns(p, scene) {
            let filled = pool.map_or(Filled::Single, Filled::Pool);
            self.add(kind, filled, false);
        }
        // Each kind newly held adds its code to the work: its fields'
        // defaults, run as it is spawned, and its handlers and script. A
        // kind's code is walked once per scene.
        let mut seen = 0;
        loop {
            for s in &self.out[seen..] {
                let k = s.kind.index();
                if !walked[k] {
                    walked[k] = true;
                    let d = &p.kinds[k];
                    let defaults = d.fields.iter().filter_map(|f| f.decl.default.as_ref());
                    work.extend(owner_work(&d.handlers, &d.script, defaults));
                }
            }
            seen = self.out.len();
            let Some(w) = work.pop() else {
                break;
            };
            let mut found: Vec<(KindId, Filled)> = Vec::new();
            let mut see = |s: &ast::Stmt| {
                spawns_of(s, &mut |sp| found.extend(kind_spawn(sp)));
                calls_of(s, &mut |c| {
                    for (pool, kind) in self.passed(c) {
                        found.push((kind, Filled::Passed(pool)));
                    }
                });
            };
            match w {
                Work::Block(b) => reach.walk(b, &mut see),
                Work::Expr(e) => {
                    reach.walk_expr(e, &mut see);
                    exprs_spawns(e, &mut |sp| found.extend(kind_spawn(sp)));
                    exprs_calls(e, &mut |c| {
                        for (pool, kind) in self.passed(c) {
                            found.push((kind, Filled::Passed(pool)));
                        }
                    });
                }
            }
            for (k, filled) in found {
                self.add(k, filled, true);
            }
        }
    }

    fn add(&mut self, kind: KindId, filled: Filled, by_code: bool) {
        match self
            .out
            .iter_mut()
            .find(|s| s.kind == kind && s.filled == filled)
        {
            Some(s) => s.by_code |= by_code,
            None => self.out.push(SceneSpawn {
                kind,
                filled,
                by_code,
            }),
        }
    }

    /// The declared pools `c` passes to a parameter its callee spawns
    /// into, each with its kind.
    fn passed(&mut self, c: &ast::Call) -> Vec<(PoolId, KindId)> {
        let (Callee::Proc(id) | Callee::Task(id)) = c.callee else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for (j, a) in c.args.iter().enumerate() {
            if let Arg::Value(x) = a
                && let ExprKind::Name(Name::Pool(pool)) = x.kind
                && self.spawns_into(id, ParamIx(j as u32))
            {
                out.push((pool, self.p.pools[pool.index()].kind));
            }
        }
        out
    }

    /// Whether callable `id` spawns into its parameter `i`, directly or
    /// by passing it to a callee that does. The call graph is acyclic
    /// (04 §5); a cycle reads as no spawn.
    fn spawns_into(&mut self, id: CallableId, i: ParamIx) -> bool {
        if let Some(&known) = self.params.get(&(id, i)) {
            return known;
        }
        self.params.insert((id, i), false);
        let p = self.p;
        let mut direct = false;
        let mut onward: Vec<(CallableId, ParamIx)> = Vec::new();
        crate::reach::visit(&p.callables[id.index()].body.block, &mut |s| {
            spawns_of(s, &mut |sp| {
                if sp.into == SpawnTarget::Param(i) {
                    direct = true;
                }
            });
            calls_of(s, &mut |c| {
                if let Callee::Proc(to) | Callee::Task(to) = c.callee {
                    for (j, a) in c.args.iter().enumerate() {
                        if let Arg::Value(x) = a
                            && matches!(x.kind, ExprKind::Name(Name::Param(n)) if n == i)
                        {
                            onward.push((to, ParamIx(j as u32)));
                        }
                    }
                }
            });
        });
        let spawns = direct || onward.into_iter().any(|(to, j)| self.spawns_into(to, j));
        self.params.insert((id, i), spawns);
        spawns
    }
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
