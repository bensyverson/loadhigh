//! What a map handle can hold, for D-TILE-AT-TILESETS (tile_handles.rs):
//! the maps that flow into each callable's `map` parameter and each `fn`'s
//! `map` result, read from the source once and solved to a fixed point.
//! See tile_handles.rs for which handles are followed.

use std::collections::{BTreeSet, HashMap};

use ldh_syntax::NodeKind;
use ldh_syntax::ast::{Arg, Expr, Item, ItemKind, Node, Place, exprs_of};

use crate::program::{CheckedProgram, NodeKey, Resolution};
use crate::symbols::Def;
use crate::tiles::TileIndex;
use crate::ty::AssetKind;

/// A place a handle's maps flow into: a callable's `map` parameter, by
/// index, or a `fn`'s result.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Slot<'a> {
    Param(&'a str, usize),
    Ret(&'a str),
}

/// Where an expression stands: its file and item.
#[derive(Clone, Copy)]
pub(crate) struct Ctx<'a> {
    pub file: usize,
    pub item: Item<'a>,
}

impl<'a> Ctx<'a> {
    pub fn name(&self) -> &'a str {
        self.item.name().map_or("", |n| n.text)
    }
}

/// What an expression can hold: maps by their declaration index, and the
/// slots whose maps it holds too.
#[derive(Default)]
pub(crate) struct Held<'a> {
    pub maps: BTreeSet<usize>,
    pub slots: Vec<Slot<'a>>,
}

pub(crate) struct Facts<'p, 'a> {
    program: &'p CheckedProgram<'a>,
    /// Every map in declaration order, with its tileset where known.
    pub maps: Vec<(&'a str, Option<&'a str>)>,
    map_index: HashMap<&'a str, usize>,
    /// Each top-level `let` whose value is an array literal.
    arrays: HashMap<&'a str, (usize, Node<'a>)>,
    /// Each scene's `map` setting: the name and whether it is indexed.
    scene_maps: HashMap<&'a str, (&'a str, bool)>,
    /// Each callable's `map` parameters' names, by index.
    map_params: HashMap<&'a str, Vec<Option<&'a str>>>,
    /// The expressions that flow into each slot.
    sources: HashMap<Slot<'a>, Vec<(Ctx<'a>, Expr<'a>)>>,
}

fn is_map_type(t: Option<ldh_syntax::ast::TypeRef<'_>>) -> bool {
    t.is_some_and(|t| t.0.text().trim() == "map")
}

/// The callee name and arguments of a call node, when the callee is a
/// bare name: `f(x)` as an expression or a statement, `await f(x)`.
pub(crate) fn call_parts(n: Node<'_>) -> Option<(Node<'_>, Vec<Arg<'_>>)> {
    let callee = match n.kind() {
        NodeKind::CallExpr => n
            .children()
            .next()
            .filter(|c| c.kind() == NodeKind::NameRef)?,
        NodeKind::CallStmt | NodeKind::WaitExpr => {
            let place = n.child(NodeKind::Place)?;
            if !Place(place).segments().is_empty() || n.child(NodeKind::Args).is_none() {
                return None;
            }
            place
        }
        _ => return None,
    };
    let args = n
        .child(NodeKind::Args)
        .into_iter()
        .flat_map(|a| a.children().filter_map(Arg::cast))
        .collect();
    Some((callee, args))
}

impl<'p, 'a> Facts<'p, 'a> {
    fn resolution(&self, file: usize, n: Node<'_>) -> Option<&Resolution> {
        self.program.resolutions.get(&NodeKey::of(file, n))
    }

    pub fn collect(program: &'p CheckedProgram<'a>) -> Self {
        let mut f = Facts {
            program,
            maps: Vec::new(),
            map_index: HashMap::new(),
            arrays: HashMap::new(),
            scene_maps: HashMap::new(),
            map_params: HashMap::new(),
            sources: HashMap::new(),
        };
        for (file, parse) in program.files.iter().enumerate() {
            let tiles = TileIndex::build(parse);
            for item in parse.file().items() {
                let Some(name) = item.name().map(|n| n.text) else {
                    continue;
                };
                match item.kind {
                    ItemKind::Map => {
                        f.map_index.insert(name, f.maps.len());
                        f.maps.push((name, tiles.map_set(name)));
                    }
                    ItemKind::Const => {
                        if let Some(Expr::List(l)) = item.binding().and_then(|b| b.init()) {
                            f.arrays.insert(name, (file, l.0));
                        }
                    }
                    ItemKind::Scene => {
                        let node = Node::new(item.syntax(), item.source_text());
                        let decl = node
                            .node
                            .descendants()
                            .into_iter()
                            .find(|d| d.kind == NodeKind::MapDecl)
                            .map(|d| Node::new(d, node.source));
                        if let Some(d) = decl
                            && let Some(w) = d.words().nth(1)
                        {
                            let indexed = d.has_token(ldh_syntax::TokenKind::LBrack);
                            f.scene_maps.insert(name, (w.text, indexed));
                        }
                    }
                    ItemKind::Fn | ItemKind::Proc | ItemKind::Task => {
                        f.callable(Ctx { file, item }, name);
                    }
                    _ => {}
                }
            }
        }
        f.calls();
        f
    }

    /// A callable's `map` parameters, their defaults, and, for a `fn`
    /// returning `map`, its `return`s.
    fn callable(&mut self, ctx: Ctx<'a>, name: &'a str) {
        let item = ctx.item;
        let Some(c) = item.callable() else { return };
        let params: Vec<Option<&'a str>> = c
            .params()
            .map(|p| {
                is_map_type(p.ty())
                    .then(|| p.name().map(|n| n.text))
                    .flatten()
            })
            .collect();
        for (i, p) in c.params().enumerate() {
            if let (Some(_), Some(d)) = (params[i], p.default()) {
                self.sources
                    .entry(Slot::Param(name, i))
                    .or_default()
                    .push((ctx, d));
            }
        }
        self.map_params.insert(name, params);
        if item.kind == ItemKind::Fn && is_map_type(c.ret()) {
            let node = Node::new(item.syntax(), item.source_text());
            for r in node.node.descendants() {
                if r.kind == NodeKind::ReturnStmt
                    && let Some(e) = exprs_of(Node::new(r, node.source)).next()
                {
                    self.sources
                        .entry(Slot::Ret(name))
                        .or_default()
                        .push((ctx, e));
                }
            }
        }
    }

    /// Every call's map arguments flow into its callee's parameters.
    fn calls(&mut self) {
        let program = self.program;
        for (file, parse) in program.files.iter().enumerate() {
            for item in parse.file().items() {
                let ctx = Ctx { file, item };
                let node = Node::new(item.syntax(), item.source_text());
                for d in node.node.descendants() {
                    let Some((callee, args)) = call_parts(Node::new(d, node.source)) else {
                        continue;
                    };
                    if !matches!(
                        self.resolution(file, callee),
                        Some(Resolution::Item(Def::Fn | Def::Proc | Def::Task))
                    ) {
                        continue;
                    }
                    let Some(name) = callee.words().next().map(|w| w.text) else {
                        continue;
                    };
                    let Some(params) = self.map_params.get(name) else {
                        continue;
                    };
                    let mut slots = Vec::new();
                    for (i, a) in args.iter().enumerate() {
                        let at = match a.label() {
                            Some(l) => params.iter().position(|p| *p == Some(l.text)),
                            None => Some(i),
                        };
                        if let Some(at) = at
                            && params.get(at).copied().flatten().is_some()
                            && let Some(v) = a.value()
                        {
                            slots.push((Slot::Param(name, at), v));
                        }
                    }
                    for (slot, v) in slots {
                        self.sources.entry(slot).or_default().push((ctx, v));
                    }
                }
            }
        }
    }

    /// What `e`, at `ctx`, can hold.
    pub fn held(&self, ctx: Ctx<'a>, e: Expr<'a>, out: &mut Held<'a>) {
        match e {
            Expr::Paren(p) => {
                if let Some(i) = p.inner() {
                    self.held(ctx, i, out);
                }
            }
            Expr::Name(n) => {
                let Some(name) = n.name().map(|w| w.text) else {
                    return;
                };
                match self.resolution(ctx.file, n.0) {
                    Some(Resolution::Item(Def::Asset(AssetKind::Map))) => {
                        out.maps.extend(self.map_index.get(name).copied());
                    }
                    // A whole `let` array is not a handle: D-TYPE-MISMATCH
                    // (tiles.rs ▸ array_as_map; review rv21 F6).
                    Some(Resolution::Param) => {
                        let callable = ctx.name();
                        let at = self
                            .map_params
                            .get(callable)
                            .and_then(|ps| ps.iter().position(|p| *p == Some(name)));
                        if let Some(at) = at {
                            out.slots.push(Slot::Param(callable, at));
                        }
                    }
                    _ => {}
                }
            }
            Expr::Index(_) => {
                if let Some(name) = self.indexed_array(ctx, e) {
                    self.array(name, out);
                }
            }
            Expr::MapOf(m) => {
                if let Some(Expr::Name(n)) = m.base()
                    && let Some(Resolution::Item(Def::Scene)) = self.resolution(ctx.file, n.0)
                    && let Some(name) = n.name()
                {
                    self.scene(name.text, out);
                }
            }
            Expr::SceneMap(_) if ctx.item.kind == ItemKind::Scene => self.scene(ctx.name(), out),
            Expr::Call(_) => {
                if let Some(name) = self.map_fn(ctx, e) {
                    out.slots.push(Slot::Ret(name));
                }
            }
            _ => {}
        }
    }

    /// The top-level `let` array `e` indexes: `LEVELS` in `LEVELS[i]`.
    fn indexed_array(&self, ctx: Ctx<'a>, e: Expr<'a>) -> Option<&'a str> {
        let Expr::Index(i) = e else { return None };
        let Some(Expr::Name(n)) = i.base() else {
            return None;
        };
        match self.resolution(ctx.file, n.0) {
            Some(Resolution::Item(Def::Const)) => n.name().map(|w| w.text),
            _ => None,
        }
    }

    /// The declared `fn` `e` calls: `pick` in `pick(k)`.
    fn map_fn(&self, ctx: Ctx<'a>, e: Expr<'a>) -> Option<&'a str> {
        let Expr::Call(c) = e else { return None };
        let Some(Expr::Name(n)) = c.callee() else {
            return None;
        };
        match self.resolution(ctx.file, n.0) {
            Some(Resolution::Item(Def::Fn)) => n.name().map(|w| w.text),
            _ => None,
        }
    }

    /// The one cause a handle's maps come from, which one change cures
    /// (rulings ▸ Forty-seventh round 5): an indexed handle's array
    /// (`LEVELS[i]` and `LEVELS[j]` are one), a call's `fn`, or else the
    /// handle as written.
    pub fn cause(&self, ctx: Ctx<'a>, e: Expr<'a>) -> String {
        if let Expr::Paren(p) = e
            && let Some(i) = p.inner()
        {
            return self.cause(ctx, i);
        }
        if let Some(a) = self.indexed_array(ctx, e) {
            return format!("{a}[]");
        }
        if let Some(f) = self.map_fn(ctx, e) {
            return format!("{f}()");
        }
        e.syntax().text().trim().to_owned()
    }

    /// The maps a top-level `let` array names.
    fn array(&self, name: &str, out: &mut Held<'a>) {
        let Some((file, list)) = self.arrays.get(name) else {
            return;
        };
        for e in exprs_of(*list) {
            if let Expr::Name(n) = e
                && let Some(Resolution::Item(Def::Asset(AssetKind::Map))) =
                    self.resolution(*file, n.0)
                && let Some(w) = n.name()
            {
                out.maps.extend(self.map_index.get(w.text).copied());
            }
        }
    }

    /// The maps scene `scene` can show.
    fn scene(&self, scene: &str, out: &mut Held<'a>) {
        match self.scene_maps.get(scene) {
            Some((name, false)) => out.maps.extend(self.map_index.get(name).copied()),
            Some((name, true)) => self.array(name, out),
            None => {}
        }
    }

    /// Each slot's maps, to a fixed point over the slots that feed it: a
    /// worklist, so a slot is revisited only when a slot it feeds from
    /// gains a map, and a chain of `n` parameters settles in `n` steps per
    /// map (review rv21 F7).
    pub fn solve(&self) -> HashMap<Slot<'a>, BTreeSet<usize>> {
        let mut value: HashMap<Slot<'a>, BTreeSet<usize>> = HashMap::new();
        // The slots each slot feeds.
        let mut feeds: HashMap<Slot<'a>, Vec<Slot<'a>>> = HashMap::new();
        for (slot, srcs) in &self.sources {
            let mut held = Held::default();
            for (ctx, e) in srcs {
                self.held(*ctx, *e, &mut held);
            }
            for dep in held.slots {
                feeds.entry(dep).or_default().push(*slot);
            }
            value.entry(*slot).or_default().extend(held.maps);
        }
        let mut work: Vec<Slot<'a>> = value
            .iter()
            .filter(|(_, v)| !v.is_empty())
            .map(|(s, _)| *s)
            .collect();
        while let Some(from) = work.pop() {
            let Some(users) = feeds.get(&from) else {
                continue;
            };
            let maps = value.get(&from).cloned().unwrap_or_default();
            for to in users {
                let v = value.entry(*to).or_default();
                let before = v.len();
                v.extend(maps.iter().copied());
                if v.len() != before {
                    work.push(*to);
                }
            }
        }
        value
    }
}
