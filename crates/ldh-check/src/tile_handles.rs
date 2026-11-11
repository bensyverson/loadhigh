//! D-TILE-AT-TILESETS (03 ▸ Asset handles; rulings ▸ Twelfth round 4 and
//! 8, Forty-third round 3): `tile_at(m, …)` and `settile(m, …)` through a
//! map handle need every map the handle can hold to share one tileset.
//! `props_at` needs none (08's remedy).
//!
//! What a handle can hold is read from the source, once, after the walk:
//! a map's declared name; a `map` parameter holds what each call of its
//! callable passes it (positionally or by label) and its default; a `fn`
//! returning `map` holds what its `return`s give; an element of a
//! top-level `let` array of maps holds any of them; `Level.map`, and bare
//! `map` inside scene `Level`, hold what `Level` can show (its `map NAME`
//! or `map LETARRAY[i]`). A local, a `var`, a field and anything else add
//! nothing, the silent side: the rule fires only where two maps the
//! analysis does see have two tilesets. A handle named directly is
//! tiles.rs's case, which types the result instead. tiles.rs reads one
//! file, and so does a map's tileset here; the handles are followed
//! across files.

use std::collections::{BTreeSet, HashMap};

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::NodeKind;
use ldh_syntax::ast::{Arg, Expr, Item, ItemKind, Node, Place, exprs_of};

use crate::program::{CheckedProgram, NodeKey, Resolution};
use crate::symbols::Def;
use crate::tiles::TileIndex;
use crate::ty::AssetKind;

/// A place a handle's maps flow into: a callable's `map` parameter, by
/// index, or a `fn`'s result.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Slot<'a> {
    Param(&'a str, usize),
    Ret(&'a str),
}

/// Where an expression stands: its file and item.
#[derive(Clone, Copy)]
struct Ctx<'a> {
    file: usize,
    item: Item<'a>,
}

impl<'a> Ctx<'a> {
    fn name(&self) -> &'a str {
        self.item.name().map_or("", |n| n.text)
    }
}

/// A use to judge: the call's name, its handle argument and where it is.
struct Use<'a> {
    call: &'static str,
    handle: Expr<'a>,
    ctx: Ctx<'a>,
}

/// What an expression can hold: maps by their declaration index, and the
/// slots whose maps it holds too.
#[derive(Default)]
struct Held<'a> {
    maps: BTreeSet<usize>,
    slots: Vec<Slot<'a>>,
}

struct Facts<'p, 'a> {
    program: &'p CheckedProgram<'a>,
    /// Every map in declaration order, with its tileset where known.
    maps: Vec<(&'a str, Option<&'a str>)>,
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

    fn collect(program: &'p CheckedProgram<'a>) -> Self {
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
                        let Some(c) = item.callable() else { continue };
                        let ctx = Ctx { file, item };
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
                                f.sources
                                    .entry(Slot::Param(name, i))
                                    .or_default()
                                    .push((ctx, d));
                            }
                        }
                        f.map_params.insert(name, params);
                        if item.kind == ItemKind::Fn && is_map_type(c.ret()) {
                            let node = Node::new(item.syntax(), item.source_text());
                            for r in node.node.descendants() {
                                if r.kind == NodeKind::ReturnStmt
                                    && let Some(e) = exprs_of(Node::new(r, node.source)).next()
                                {
                                    f.sources.entry(Slot::Ret(name)).or_default().push((ctx, e));
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        // Every call's map arguments flow into its callee's parameters.
        for (file, parse) in program.files.iter().enumerate() {
            for item in parse.file().items() {
                let ctx = Ctx { file, item };
                let node = Node::new(item.syntax(), item.source_text());
                for d in node.node.descendants() {
                    let Some((callee, args)) = call_parts(Node::new(d, node.source)) else {
                        continue;
                    };
                    if !matches!(
                        f.resolution(file, callee),
                        Some(Resolution::Item(Def::Fn | Def::Proc | Def::Task))
                    ) {
                        continue;
                    }
                    let Some(name) = callee.words().next().map(|w| w.text) else {
                        continue;
                    };
                    let Some(params) = f.map_params.get(name) else {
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
                        f.sources.entry(slot).or_default().push((ctx, v));
                    }
                }
            }
        }
        f
    }

    /// What `e`, at `ctx`, can hold.
    fn held(&self, ctx: Ctx<'a>, e: Expr<'a>, out: &mut Held<'a>) {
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
            Expr::Index(i) => {
                if let Some(Expr::Name(n)) = i.base()
                    && let Some(Resolution::Item(Def::Const)) = self.resolution(ctx.file, n.0)
                    && let Some(name) = n.name()
                {
                    self.array(name.text, out);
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
            Expr::Call(c) => {
                if let Some(Expr::Name(n)) = c.callee()
                    && let Some(Resolution::Item(Def::Fn)) = self.resolution(ctx.file, n.0)
                    && let Some(name) = n.name()
                {
                    out.slots.push(Slot::Ret(name.text));
                }
            }
            _ => {}
        }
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
    fn solve(&self) -> HashMap<Slot<'a>, BTreeSet<usize>> {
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

/// The `tile_at` and `settile` calls whose map argument is not a map's
/// declared name.
fn uses<'a>(program: &CheckedProgram<'a>) -> Vec<Use<'a>> {
    let mut out = Vec::new();
    for (file, parse) in program.files.iter().enumerate() {
        for item in parse.file().items() {
            let node = Node::new(item.syntax(), item.source_text());
            for d in node.node.descendants() {
                let Some((callee, args)) = call_parts(Node::new(d, node.source)) else {
                    continue;
                };
                let call = match callee.text().trim() {
                    "tile_at" => "tile_at",
                    "settile" => "settile",
                    _ => continue,
                };
                if matches!(
                    program.resolutions.get(&NodeKey::of(file, callee)),
                    Some(Resolution::Local | Resolution::Param | Resolution::OwnerField)
                ) {
                    continue;
                }
                let Some(handle) = args.first().and_then(|a| a.value()) else {
                    continue;
                };
                if let Expr::Name(n) = handle
                    && let Some(Resolution::Item(Def::Asset(AssetKind::Map))) =
                        program.resolutions.get(&NodeKey::of(file, n.0))
                {
                    continue;
                }
                out.push(Use {
                    call,
                    handle,
                    ctx: Ctx { file, item },
                });
            }
        }
    }
    out
}

/// "a (tiles x) and b (tiles y)": one map per tileset, in declaration
/// order.
fn options(maps: &[(&str, &str)]) -> String {
    let parts: Vec<String> = maps
        .iter()
        .map(|(m, s)| format!("{m} (tiles {s})"))
        .collect();
    match parts.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        _ => parts.concat(),
    }
}

/// The item label diagnostics carry: `proc probe`, or `actor Hero,
/// handler every frame` inside a handler.
pub(crate) fn label(item: &Item<'_>, at: usize) -> String {
    let words = item.item_words();
    let base = format!(
        "{} {}",
        words.first().map_or("", |w| w.text),
        item.name().map_or("", |n| n.text)
    );
    for h in item.handlers() {
        let (start, end) = h.0.range();
        if (start..end).contains(&at) {
            return format!("{base}, handler {}", h.trigger().map_or("", |t| t.0.text()));
        }
    }
    base
}

/// D-TILE-AT-TILESETS once per handle and callable, at the first `tile_at`
/// or `settile` (counting the others) whose handle can
/// hold maps of two tilesets.
pub(crate) fn check(program: &CheckedProgram<'_>) -> Vec<Diagnostic> {
    let uses = uses(program);
    if uses.is_empty() {
        return Vec::new();
    }
    let facts = Facts::collect(program);
    let solved = facts.solve();
    // Once per handle and callable, at its first use in source order, the
    // others counted (rulings ▸ Forty-seventh round 5): one change, which
    // maps are passed, cures them all.
    let mut causes: Vec<(Use<'_>, String, usize)> = Vec::new();
    let mut index: HashMap<(usize, usize, &str), usize> = HashMap::new();
    for u in uses {
        let mut held = Held::default();
        facts.held(u.ctx, u.handle, &mut held);
        let mut maps = held.maps;
        for s in &held.slots {
            maps.extend(solved.get(s).into_iter().flatten().copied());
        }
        let mut sets: Vec<(&str, &str)> = Vec::new();
        for m in maps {
            if let (name, Some(set)) = facts.maps[m]
                && !sets.iter().any(|(_, s)| *s == set)
            {
                sets.push((name, set));
            }
        }
        if sets.len() < 2 {
            continue;
        }
        let (item_at, _) = Node::new(u.ctx.item.syntax(), u.ctx.item.source_text()).range();
        let key = (u.ctx.file, item_at, u.handle.syntax().text().trim());
        match index.get(&key) {
            Some(&i) => causes[i].2 += 1,
            None => {
                index.insert(key, causes.len());
                causes.push((u, options(&sets), 0));
            }
        }
    }
    causes
        .into_iter()
        .map(|(u, options, more)| diagnostic(program, &u, &options, more))
        .collect()
}

/// D-TILE-AT-TILESETS at use `u`, whose handle can hold `options` (one
/// map per tileset), counting `more` other uses of the handle in its
/// callable.
fn diagnostic(program: &CheckedProgram<'_>, u: &Use<'_>, options: &str, more: usize) -> Diagnostic {
    let parse = &program.files[u.ctx.file];
    let (start, end) = u.handle.syntax().range();
    let text = u.handle.syntax().text().trim();
    let args = [("call", u.call), ("map", text), ("options", options)];
    let span = parse.span(start, end);
    let d = if more == 0 {
        Diagnostic::from_catalog(Code::TileAtTilesets, span, &args)
    } else {
        let more = crate::scene_current::more_places(more);
        let item = format!(
            "{} {}",
            u.ctx.item.item_words().first().map_or("", |w| w.text),
            u.ctx.name()
        );
        let mut all = args.to_vec();
        all.extend([("more", more.as_str()), ("item", item.as_str())]);
        Diagnostic::from_catalog_also(Code::TileAtTilesets, span, &all)
    };
    d.expect("08's template, filled with its holes")
        .with_item(label(&u.ctx.item, start))
}
