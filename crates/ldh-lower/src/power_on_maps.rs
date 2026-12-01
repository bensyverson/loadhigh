//! The `ram` maps a computed `var`'s power-on start can read
//! (power_on.rs), whose shadows power-on must load: a map it names, or what
//! a `map` parameter's callers pass, followed through calls. Any other map
//! value (a local, an element, a `let`) can be every map of its tileset.

use std::collections::BTreeSet;

use ldh_ir::ast::{
    self, Arg, AssetData, AssetId, Builtin, Callee, ExprKind, MapCells, Name, StmtKind,
};

use crate::map_args::is_map;
use crate::model::Model;
use crate::reach::{expr_children, stmt_roots};

/// What a map value can be.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Source {
    Map(AssetId),
    /// Any map of this tileset; of any, for None.
    Tileset(Option<AssetId>),
}

type Sources = BTreeSet<Source>;

struct Walk<'a> {
    p: &'a ast::Program,
    /// By callable, then parameter: what its callers pass.
    params: Vec<Vec<Sources>>,
    /// By callable: whether a start reaches it.
    reached: Vec<bool>,
    /// Callables to walk again, their parameters having grown.
    queue: Vec<usize>,
    read: Sources,
}

/// The `ram` maps the computed starts, each a statement of `starts`, can
/// read.
pub(crate) fn ram_maps_read(m: &Model<'_>, starts: &ast::Block) -> Vec<AssetId> {
    let p = m.p;
    let mut w = Walk {
        p,
        params: (p.callables.iter())
            .map(|c| vec![Sources::new(); c.params.len()])
            .collect(),
        reached: vec![false; p.callables.len()],
        queue: Vec::new(),
        read: Sources::new(),
    };
    w.block(starts, None);
    // The sets only grow, so this ends.
    while let Some(id) = w.queue.pop() {
        let own = w.params[id].clone();
        w.block(&p.callables[id].body.block, Some(&own));
    }
    (0..p.assets.len() as u32)
        .map(AssetId)
        .filter(|&a| match &p.assets[a.index()].data {
            AssetData::Map(d) if d.storage.cells == MapCells::Ram => {
                w.read.iter().any(|&s| match s {
                    Source::Map(x) => x == a,
                    Source::Tileset(t) => t.is_none_or(|t| t == d.tileset),
                })
            }
            _ => false,
        })
        .collect()
}

impl Walk<'_> {
    /// Every statement of `block`, whose parameters hold `own`.
    fn block(&mut self, block: &ast::Block, own: Option<&[Sources]>) {
        ldh_ir::reach::visit(block, &mut |s| match &s.kind {
            StmtKind::Call(c) => {
                self.call(c, own);
                for e in stmt_roots(s) {
                    self.expr(e, own);
                }
            }
            _ => {
                for e in stmt_roots(s) {
                    self.expr(e, own);
                }
            }
        });
    }

    /// Every read and call `e` makes, through the defaults it leaves out,
    /// which name no parameter of the code leaving them out.
    fn expr(&mut self, e: &ast::Expr, own: Option<&[Sources]>) {
        let mut seen: Vec<ast::DefaultOf> = Vec::new();
        let mut stack = vec![(e, own)];
        while let Some((e, own)) = stack.pop() {
            match &e.kind {
                ExprKind::Default(d) => {
                    if !seen.contains(d) {
                        seen.push(*d);
                        stack.extend(crate::composite::default_of(self.p, d).map(|e| (e, None)));
                    }
                    continue;
                }
                ExprKind::Call(c) | ExprKind::ChainCall(c) => self.call(c, own),
                _ => {}
            }
            stack.extend(expr_children(e).into_iter().map(|e| (e, own)));
        }
    }

    /// A map read recorded, or a callee's map parameters given what this
    /// call passes.
    fn call(&mut self, c: &ast::Call, own: Option<&[Sources]>) {
        match c.callee {
            Callee::Builtin(Builtin::TileAt | Builtin::PropsAt) => {
                if let Some(Arg::Value(map)) = c.args.first() {
                    let from = self.sources(map, own);
                    self.read.extend(from);
                }
            }
            Callee::Fn(id) | Callee::Proc(id) | Callee::Task(id) => {
                let id = id.index();
                let mut grew = !std::mem::replace(&mut self.reached[id], true);
                let p = self.p;
                for (i, (param, arg)) in p.callables[id].params.iter().zip(&c.args).enumerate() {
                    if !is_map(&param.ty) {
                        continue;
                    }
                    let from = match arg {
                        Arg::Value(e) => self.sources(e, own),
                        Arg::Inout(_) => Sources::from([Source::Tileset(None)]),
                    };
                    for s in from {
                        grew |= self.params[id][i].insert(s);
                    }
                }
                if grew {
                    self.queue.push(id);
                }
            }
            Callee::Builtin(_) | Callee::Ring(_) => {}
        }
    }

    /// What map value `e` can be.
    fn sources(&self, e: &ast::Expr, own: Option<&[Sources]>) -> Sources {
        match &e.kind {
            ExprKind::Name(Name::Asset(a)) => return Sources::from([Source::Map(*a)]),
            ExprKind::Name(Name::Param(i)) => {
                if let Some(held) = own.and_then(|o| o.get(i.index())) {
                    return held.clone();
                }
            }
            ExprKind::Default(d) => {
                if let Some(e) = crate::composite::default_of(self.p, d) {
                    return self.sources(e, None);
                }
            }
            _ => {}
        }
        Sources::from([Source::Tileset(match e.ty {
            ast::Type::Map(t) => Some(t),
            _ => None,
        })])
    }
}
