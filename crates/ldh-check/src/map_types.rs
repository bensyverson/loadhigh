//! Map handle types (03 ▸ Asset handles; rulings ▸ Sixty-seventh round 9):
//! a handle of type `cave.Map` holds only maps of tileset `cave`, and a bare
//! `map` is the one tileset's handle in a program that declares one, or a
//! handle of any tileset (`Ty::Asset(Map)`) in a program of several.
//!
//! A map's declared name is its tileset's handle (tiles.rs ▸ the map's
//! tileset); a scene's map, bare `map` inside the scene or `S.map` outside
//! it, is the handle of what the scene can show, its `map NAME` or `map
//! LETARRAY[i]`; two handles of different tilesets meet as a bare `map`.
//! Every file of the game is read ([`GameMaps`]), so a map, scene or `let`
//! array declared in another file types as one in this file does (review
//! rv58 F3), and so is a map's tileset (tiles.rs; review rv60 F2). A map
//! of no known tileset is a bare `map` (review rv60 F5).

use std::collections::{HashMap, HashSet};

use ldh_syntax::ast::{Expr, Item, ItemKind, Node, exprs_of};
use ldh_syntax::{NodeKind, TokenKind};

use crate::symbols::Symbols;
use crate::ty::{AssetKind, Ty};

/// The bare `map` of a program of several tilesets: a handle of any.
pub(crate) const ANY_MAP: Ty = Ty::Asset(AssetKind::Map);

impl<'a> Symbols<'a> {
    /// The program's tileset, where it declares exactly one.
    pub(crate) fn one_tileset(&self) -> Option<&'a str> {
        match self.tilesets.as_slice() {
            [s] => Some(s),
            _ => None,
        }
    }

    /// Whether the program declares two tilesets or more, where a bare
    /// `map` reaching `tile_at` or `settile` is refused.
    pub(crate) fn several_tilesets(&self) -> bool {
        self.tilesets.len() > 1
    }

    /// The handle type of a map of tileset `set`, where it is known: that
    /// tileset's `set.Map`; else the one tileset's, or a handle of any.
    /// Bare `map` written as a type is `map_handle(None)`.
    pub(crate) fn map_handle(&self, set: Option<&str>) -> Ty {
        match set.or_else(|| self.one_tileset()) {
            Some(s) => Ty::Map(s.to_owned()),
            None => ANY_MAP,
        }
    }

    /// `set.Map` written as a type, where `set` is a tileset.
    pub(crate) fn tileset_map(&self, set: &str) -> Option<Ty> {
        self.tilesets
            .contains(&set)
            .then(|| Ty::Map(set.to_owned()))
    }
}

/// The game's maps, read from every file: each map's tileset (the game's
/// [`TileIndex`]), each top-level `let` whose value is
/// an array literal of the game's maps alone, and each scene's `map`
/// setting. A name declared twice keeps its first declaration.
#[derive(Debug, Default)]
pub struct GameMaps<'a> {
    arrays: HashMap<&'a str, Vec<&'a str>>,
    scenes: HashMap<&'a str, Shown<'a>>,
}

impl<'a> GameMaps<'a> {
    pub(crate) fn collect(files: &'a [ldh_syntax::Parse]) -> Self {
        let mut out = GameMaps::default();
        let mut maps: HashSet<&'a str> = HashSet::new();
        let mut lists: Vec<(&'a str, Vec<&'a str>)> = Vec::new();
        for parse in files {
            for item in parse.file().items() {
                let Some(name) = item.name().map(|n| n.text) else {
                    continue;
                };
                match item.kind {
                    ItemKind::Map => {
                        maps.insert(name);
                    }
                    ItemKind::Const => {
                        if let Some(names) =
                            item.binding().and_then(|b| b.init()).and_then(listed_names)
                        {
                            lists.push((name, names));
                        }
                    }
                    ItemKind::Scene => {
                        if let Some(shown) = scene_shows(&item) {
                            out.scenes.entry(name).or_insert(shown);
                        }
                    }
                    _ => {}
                }
            }
        }
        for (name, elems) in lists {
            if !elems.is_empty() && elems.iter().all(|e| maps.contains(e)) {
                out.arrays.entry(name).or_insert(elems);
            }
        }
        out
    }
}

/// What a scene's `map` setting names: a map, or an element of a
/// top-level `let` array (`map LEVELS[stage]`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Shown<'a> {
    Map(&'a str),
    Element(&'a str),
}

/// What scene `item`'s `map` setting names, if it has one.
pub(crate) fn scene_shows<'a>(item: &Item<'a>) -> Option<Shown<'a>> {
    let node = Node::new(item.syntax(), item.source_text());
    let decl = node
        .node
        .descendants()
        .into_iter()
        .find(|d| d.kind == NodeKind::MapDecl)
        .map(|d| Node::new(d, node.source))?;
    let name = decl.words().nth(1)?.text;
    Some(if decl.has_token(TokenKind::LBrack) {
        Shown::Element(name)
    } else {
        Shown::Map(name)
    })
}

/// The names of a top-level `let`'s array literal, each a bare name; None
/// for any other element.
pub(crate) fn listed_names<'a>(e: Expr<'a>) -> Option<Vec<&'a str>> {
    let Expr::List(l) = e else { return None };
    exprs_of(l.0)
        .map(|e| match e {
            Expr::Name(n) => n.name().map(|w| w.text),
            _ => None,
        })
        .collect()
}

/// The top-level `let`s of every file, by name, each with its value: what
/// a `map NAME` or `map NAME[i]` may name through `let`s that alias a map
/// or an array of them (`let M = flip`, `let A = [flat, M]`, `let B = A`).
/// A name declared twice keeps its first declaration.
pub(crate) struct MapLets<'a> {
    inits: HashMap<&'a str, Expr<'a>>,
}

impl<'a> MapLets<'a> {
    pub(crate) fn collect(files: &'a [ldh_syntax::Parse]) -> Self {
        let mut inits = HashMap::new();
        for parse in files {
            for item in parse.file().items().filter(|i| i.kind == ItemKind::Const) {
                let Some(name) = item.name() else { continue };
                if let Some(init) = item.binding().and_then(|b| b.init()) {
                    inits.entry(name.text).or_insert(init);
                }
            }
        }
        Self { inits }
    }

    /// The names a top-level `name` can hold, in reading order, that are
    /// no `let` themselves (so the maps among them): its own name when it
    /// is no `let`; else every such name in its value, through names,
    /// parentheses, index bases and array literals, and the `let`s those
    /// name. A cycle of `let`s reaches nothing.
    pub(crate) fn reaches(&self, name: &'a str) -> Vec<&'a str> {
        enum Todo<'a> {
            Name(&'a str),
            Expr(Expr<'a>),
        }
        let mut out = Vec::new();
        let mut seen: HashSet<&'a str> = HashSet::new();
        // A stack of what is left to read, the next to read on top, so a
        // chain of lets costs heap, not stack.
        let mut todo = vec![Todo::Name(name)];
        while let Some(t) = todo.pop() {
            match t {
                Todo::Name(n) => match self.inits.get(n) {
                    Some(&init) => {
                        if seen.insert(n) {
                            todo.push(Todo::Expr(init));
                        }
                    }
                    None => out.push(n),
                },
                Todo::Expr(Expr::Name(n)) => todo.extend(n.name().map(|w| Todo::Name(w.text))),
                Todo::Expr(Expr::Paren(p)) => todo.extend(p.inner().map(Todo::Expr)),
                Todo::Expr(Expr::Index(i)) => todo.extend(i.base().map(Todo::Expr)),
                Todo::Expr(Expr::List(l)) => {
                    let elems: Vec<_> = exprs_of(l.0).collect();
                    todo.extend(elems.into_iter().rev().map(Todo::Expr));
                }
                Todo::Expr(_) => {}
            }
        }
        out
    }
}
