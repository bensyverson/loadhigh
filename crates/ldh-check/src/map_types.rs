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
//! rv58 F3); a map's tileset is still read from its own file's tilesets
//! (tiles.rs).

use std::collections::{HashMap, HashSet};

use ldh_syntax::ast::{Expr, Item, ItemKind, Node, exprs_of};
use ldh_syntax::{NodeKind, TokenKind};

use crate::check::{Checker, Owner};
use crate::symbols::{Def, Symbols};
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

/// Whether `t` is a map handle, of one tileset or of any.
pub(crate) fn is_map(t: &Ty) -> bool {
    matches!(t, Ty::Map(_) | Ty::Asset(AssetKind::Map))
}

/// Two map handle types meeting, as an array literal's elements or an
/// `if`'s two values do: the one tileset's where both are, else a handle
/// of any. None where either is no map handle.
pub(crate) fn meet(a: &Ty, b: &Ty) -> Option<Ty> {
    match (a, b) {
        (Ty::Map(x), Ty::Map(y)) if x == y => Some(a.clone()),
        _ if is_map(a) && is_map(b) => Some(ANY_MAP),
        _ => None,
    }
}

/// The game's maps, read from every file: each map's tileset (its own
/// file's [`crate::tiles::TileIndex`]), each top-level `let` whose value is
/// an array literal of the game's maps alone, and each scene's `map`
/// setting. A name declared twice keeps its first declaration.
#[derive(Debug, Default)]
pub struct GameMaps<'a> {
    sets: HashMap<&'a str, &'a str>,
    arrays: HashMap<&'a str, Vec<&'a str>>,
    scenes: HashMap<&'a str, Shown<'a>>,
}

impl<'a> GameMaps<'a> {
    pub(crate) fn collect(files: &'a [ldh_syntax::Parse]) -> Self {
        let mut out = GameMaps::default();
        let mut maps: HashSet<&'a str> = HashSet::new();
        let mut lists: Vec<(&'a str, Vec<&'a str>)> = Vec::new();
        for parse in files {
            let index = crate::tiles::TileIndex::build(parse);
            for (map, set) in index.map_tilesets() {
                out.sets.entry(map).or_insert(set);
            }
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

    /// Map `name`'s tileset, where it is known.
    pub(crate) fn set(&self, name: &str) -> Option<&'a str> {
        self.sets.get(name).copied()
    }

    /// The maps top-level `let` `name`'s array literal names, where it
    /// names the game's maps alone.
    pub(crate) fn array(&self, name: &str) -> Option<&[&'a str]> {
        self.arrays.get(name).map(Vec::as_slice)
    }

    /// What scene `scene`'s `map` setting names, where it has one.
    pub(crate) fn shown(&self, scene: &str) -> Option<Shown<'a>> {
        self.scenes.get(scene).copied()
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

impl<'a> Checker<'a, '_> {
    /// The type of map `name`'s declared name: its tileset's handle. In a
    /// program of several tilesets, Unknown where the map's tileset is not
    /// known (no one tileset of its file declares its legend's kinds, 03 ▸
    /// Revision 42): the map has a tileset the checker cannot name, which
    /// is no handle of any.
    pub(crate) fn map_name_ty(&self, name: &str) -> Ty {
        match self.syms.maps.set(name).or_else(|| self.syms.one_tileset()) {
            Some(set) => Ty::Map(set.to_owned()),
            None => Ty::Unknown,
        }
    }

    /// The type of scene `scene`'s map (`S.map`, or bare `map` inside it):
    /// the handle of what it can show. A scene of no `map` setting may show
    /// any.
    pub(crate) fn scene_map_ty(&self, scene: &str) -> Ty {
        match self.syms.maps.shown(scene) {
            Some(Shown::Map(m)) => self.map_name_ty(m),
            Some(Shown::Element(arr)) => match self.const_type(arr) {
                Ty::Array(elem, _) => *elem,
                _ => Ty::Unknown,
            },
            None => self.syms.map_handle(None),
        }
    }

    /// `S.map`: scene `S`'s map. Out of line, off the expression walk's
    /// frame (expr.rs ▸ MAX_EXPR_DEPTH).
    #[inline(never)]
    pub(crate) fn map_of(&mut self, m: ldh_syntax::ast::MapOf<'a>) -> Ty {
        let Some(Expr::Name(n)) = m.base() else {
            return self.syms.map_handle(None);
        };
        self.def_name(n);
        match n.name() {
            Some(s) if self.syms.def(s.text) == Some(Def::Scene) => self.scene_map_ty(s.text),
            _ => self.syms.map_handle(None),
        }
    }

    /// Bare `map`: the current scene's map, which inside a scene (or a
    /// test of one) is that scene's, and elsewhere any scene's.
    #[inline(never)]
    pub(crate) fn scene_map_here(&self) -> Ty {
        match self.owner {
            Owner::Scene(s) | Owner::Test(Some(s)) => self.scene_map_ty(s),
            _ => self.syms.map_handle(None),
        }
    }

    /// The type of untyped top-level `let` `name` whose value is an array
    /// literal of the game's maps alone: an array of their handles' meet.
    pub(crate) fn map_array_ty(&self, name: &str) -> Option<Ty> {
        let elems = self.syms.maps.array(name)?;
        let mut elem: Option<Ty> = None;
        for m in elems {
            let t = self.map_name_ty(m);
            if t == Ty::Unknown {
                return None;
            }
            elem = Some(match elem {
                None => t,
                Some(e) => meet(&e, &t)?,
            });
        }
        let len = u32::try_from(elems.len()).ok()?;
        Some(Ty::Array(Box::new(elem?), Some(len)))
    }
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
