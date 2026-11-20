//! The spawn walk's summaries (split from spawns.rs): each scene's,
//! kind's, callable's and default's own spawns and the units it runs.

use std::collections::HashMap;

use super::{Filled, calls_of, spawns_of};
use crate::ast::{
    self, Arg, CallableId, Callee, DefaultOf, ExprKind, FieldIx, KindId, Name, ParamIx, PoolId,
    SpawnTarget, Spawned, StmtKind, VariantIx,
};
use crate::reach::{default_of, expr_children, stmt_roots};

/// Every unit's summary, by index: scenes first, then kinds, then
/// callables, then each default their code meets.
pub(super) fn summaries(p: &ast::Program) -> Vec<Summary> {
    let base = p.scenes.len() + p.kinds.len() + p.callables.len();
    let mut b = Build {
        p,
        summaries: (0..base).map(|_| Summary::default()).collect(),
        defaults: HashMap::new(),
        todo: Vec::new(),
        params: HashMap::new(),
    };
    for (i, d) in p.scenes.iter().enumerate() {
        let s = b.owner(d.fields.iter(), &d.settings, &d.handlers, &d.script);
        b.summaries[i] = s;
    }
    for (i, d) in p.kinds.iter().enumerate() {
        let s = b.owner(
            d.fields.iter().map(|f| &f.decl),
            &[],
            &d.handlers,
            &d.script,
        );
        b.summaries[p.scenes.len() + i] = s;
    }
    for (i, d) in p.callables.iter().enumerate() {
        let mut s = Summary::default();
        b.block(&d.body.block, &mut s);
        b.summaries[p.scenes.len() + p.kinds.len() + i] = s;
    }
    // The defaults met so far, and those their own code meets.
    while let Some((ix, d)) = b.todo.pop() {
        let mut s = Summary::default();
        b.default(d, &mut s);
        b.summaries[ix] = s;
    }
    b.summaries
}

/// A piece of code the walk summarizes once for the whole program, beside
/// each scene's start and code (its fields' defaults, a field with none at
/// its type's defaults, its handlers and its script) and each kind's
/// spawn and code, likewise.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Unit {
    /// A `proc`'s, `fn`'s or task's body.
    Callable(CallableId),
    /// A default, run where a construction or call leaves its field or
    /// parameter out, or where a place starts at its type's defaults.
    Default(DefaultOf),
}

/// What one unit's own code does: the (kind, place) its spawns fill, and
/// the units it runs (by index).
#[derive(Default)]
pub(super) struct Summary {
    pub spawns: Vec<(KindId, Filled)>,
    pub runs: Vec<usize>,
}

/// The summaries as they are built. Units are numbered scenes first, then
/// kinds, then callables, then each default in the order the code meets
/// it.
struct Build<'p> {
    p: &'p ast::Program,
    summaries: Vec<Summary>,
    defaults: HashMap<DefaultOf, usize>,
    /// The defaults numbered and not yet summarized.
    todo: Vec<(usize, DefaultOf)>,
    /// By (callable, parameter): whether the callable spawns into that
    /// pool parameter, directly or by passing it on.
    params: HashMap<(CallableId, ParamIx), bool>,
}

impl<'p> Build<'p> {
    fn unit(&mut self, u: Unit) -> usize {
        let p = self.p;
        match u {
            Unit::Callable(c) => p.scenes.len() + p.kinds.len() + c.index(),
            Unit::Default(d) => {
                let base = p.scenes.len() + p.kinds.len() + p.callables.len();
                if let Some(&ix) = self.defaults.get(&d) {
                    return ix;
                }
                let ix = base + self.defaults.len();
                debug_assert_eq!(ix, self.summaries.len());
                self.defaults.insert(d, ix);
                // Summarized in turn (`Spawns::new`); empty until then.
                self.summaries.push(Summary::default());
                self.todo.push((ix, d));
                ix
            }
        }
    }

    /// An owner's code: each field's default, or with none its type's
    /// defaults (04 ▸ Power-on: a scene's fields at its start, an actor's
    /// at its spawn), a scene's `map` expression (its index runs at the
    /// start), then each handler's test (`on press a when …`, `when …`)
    /// and body, and its script.
    fn owner<'f>(
        &mut self,
        fields: impl Iterator<Item = &'f ast::FieldDecl>,
        settings: &[ast::SceneSetting],
        handlers: &[ast::Handler],
        script: &ast::Body,
    ) -> Summary {
        let mut s = Summary::default();
        for f in fields {
            match &f.default {
                Some(e) => self.expr(e, &mut s),
                None => self.type_start(&f.ty, &mut s),
            }
        }
        for setting in settings {
            if let ast::SceneSetting::Map(e) = setting {
                self.expr(e, &mut s);
            }
        }
        for h in handlers {
            if let Some(when) = &h.when {
                self.expr(when, &mut s);
            }
            if let ast::Trigger::When(when) = &h.trigger {
                self.expr(when, &mut s);
            }
            self.block(&h.body.block, &mut s);
        }
        self.block(&script.block, &mut s);
        s
    }

    /// A default's code: its expression, or for a field with none (which
    /// no construction leaves out, D-ARG-COUNT, but a place's start
    /// reaches) its type's defaults.
    fn default(&mut self, d: DefaultOf, s: &mut Summary) {
        let p = self.p;
        if let Some(e) = default_of(p, &d) {
            self.expr(e, s);
            return;
        }
        let ty = match d {
            DefaultOf::Field(r, f) => p.records.get(r.index()).map(|r| &r.fields[f.index()].ty),
            DefaultOf::Payload(u, v, f) => p
                .unions
                .get(u.index())
                .map(|u| &u.variants[v.index()].fields[f.index()].ty),
            DefaultOf::Param(..) => None,
        };
        if let Some(ty) = ty {
            self.type_start(ty, s);
        }
    }

    /// What a place of type `ty` with no initializer runs as it starts
    /// (ldh-interp start.rs; ldh-check start_reach.rs ▸ `of_type`): each
    /// field of a record, or of a union's first variant's payload, at its
    /// default or with none its own type's defaults, an array's elements
    /// likewise; any other type starts at its zero and runs nothing.
    fn type_start(&mut self, mut ty: &ast::Type, s: &mut Summary) {
        while let ast::Type::Array(e, _) = ty {
            ty = e;
        }
        let p = self.p;
        let defaults: Vec<DefaultOf> = match *ty {
            ast::Type::Record(r) => p.records.get(r.index()).map_or_else(Vec::new, |d| {
                (0..d.fields.len())
                    .map(|i| DefaultOf::Field(r, FieldIx(i as u32)))
                    .collect()
            }),
            ast::Type::Union(u) => p
                .unions
                .get(u.index())
                .and_then(|d| d.variants.first())
                .map_or_else(Vec::new, |v| {
                    (0..v.fields.len())
                        .map(|i| DefaultOf::Payload(u, VariantIx(0), FieldIx(i as u32)))
                        .collect()
                }),
            _ => Vec::new(),
        };
        for d in defaults {
            let ix = self.unit(Unit::Default(d));
            s.runs.push(ix);
        }
    }

    /// Every statement of `block` and its nested blocks.
    fn block(&mut self, block: &ast::Block, s: &mut Summary) {
        crate::reach::visit(block, &mut |st| self.stmt(st, s));
    }

    fn stmt(&mut self, st: &ast::Stmt, s: &mut Summary) {
        match &st.kind {
            StmtKind::Spawn { spawn, .. } => s.spawns.extend(kind_spawn(spawn)),
            StmtKind::Call(c) | StmtKind::Await(ast::Wait::Task(c)) => self.call(c, s),
            _ => {}
        }
        for x in stmt_roots(st) {
            self.expr(x, s);
        }
    }

    /// An expression and every subexpression: its spawns, its calls, and
    /// the defaults it stands for. A worklist, so a deep expression costs
    /// heap, not stack.
    fn expr(&mut self, e: &ast::Expr, s: &mut Summary) {
        let mut todo = vec![e];
        while let Some(e) = todo.pop() {
            match &e.kind {
                ExprKind::Spawn(sp) => s.spawns.extend(kind_spawn(sp)),
                ExprKind::Call(c) | ExprKind::ChainCall(c) => self.call(c, s),
                ExprKind::Await(w) => {
                    if let ast::Wait::Task(c) = &**w {
                        self.call(c, s);
                    }
                }
                ExprKind::Default(d) => {
                    let ix = self.unit(Unit::Default(*d));
                    s.runs.push(ix);
                }
                _ => {}
            }
            todo.extend(expr_children(e));
        }
    }

    /// A call: its callee's body, which it runs, and each declared pool it
    /// passes to a parameter the callee spawns into. Its arguments are
    /// the caller's expressions, read where they are.
    fn call(&mut self, c: &ast::Call, s: &mut Summary) {
        if let Callee::Fn(id) | Callee::Proc(id) | Callee::Task(id) = c.callee {
            let ix = self.unit(Unit::Callable(id));
            s.runs.push(ix);
        }
        let (Callee::Proc(id) | Callee::Task(id)) = c.callee else {
            return;
        };
        for (j, a) in c.args.iter().enumerate() {
            let Arg::Value(x) = a else { continue };
            let pools = arg_pools(x);
            if pools.is_empty() || !self.spawns_into(id, ParamIx(j as u32)) {
                continue;
            }
            for pool in pools {
                let kind = self.p.pools[pool.index()].kind;
                s.spawns.push((kind, Filled::Passed(pool)));
            }
        }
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
                            && arg_leaves(x)
                                .any(|x| matches!(x.kind, ExprKind::Name(Name::Param(n)) if n == i))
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

/// The expressions a pool argument `x` can be: itself, or for an `if`
/// either branch's (ldh-check pool_param.rs ▸ arg_names; parentheses leave
/// no node in the typed AST).
fn arg_leaves(x: &ast::Expr) -> impl Iterator<Item = &ast::Expr> {
    let mut out = Vec::new();
    let mut todo = vec![x];
    while let Some(x) = todo.pop() {
        match &x.kind {
            ExprKind::If {
                then, otherwise, ..
            } => todo.extend([&**then, &**otherwise]),
            _ => out.push(x),
        }
    }
    out.into_iter()
}

/// The declared pools argument `x` can be.
fn arg_pools(x: &ast::Expr) -> Vec<PoolId> {
    arg_leaves(x)
        .filter_map(|x| match x.kind {
            ExprKind::Name(Name::Pool(p)) => Some(p),
            _ => None,
        })
        .collect()
}

/// The (kind, place) a spawn of a kind fills; none for a protocol's,
/// whose kind is the passed pool's ([`Filled::Passed`]).
pub(super) fn kind_spawn(sp: &ast::Spawn) -> Option<(KindId, Filled)> {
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
