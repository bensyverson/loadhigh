//! Tile kinds typed by their tileset (03 ▸ Asset handles): a tileset's
//! members, `tile_at`'s result and `settile`'s tile (05 ▸ Maps; rulings ▸
//! Twelfth round 4 and 8, Forty-third round 3).
//!
//! A map's tileset is the one its `tiles NAME` option names, or else the
//! one tileset that declares every tile kind of its legend (09 ▸ the
//! checker rejects a kind from another tileset in a map's legend); where
//! none or several do, its kind is Unknown. Only the file being
//! checked is read, so a map or tileset declared in another file of the
//! game leaves the kind Unknown, the silent side. `tile_at` and `settile`
//! are typed by the type of the handle they are given, `set.Map`
//! (map_types.rs; rulings ▸ Sixty-seventh round 9), with no flow analysis;
//! a handle of any tileset leaves the kind Unknown, and D-TILE-AT-TILESETS
//! refuses it where the program has several (tile_handles.rs). A whole
//! top-level `let` array of maps given as the map is D-TYPE-MISMATCH
//! ([`Checker::array_as_map`]). And `props_at`'s built-in record,
//! `TileProps` (`Symbols::tile_props`).

use std::collections::{HashMap, HashSet};

use ldh_diag::Code;
use ldh_syntax::NodeKind;
use ldh_syntax::ast::{Arg, Expr, ItemKind, Name, Node};

use crate::check::Checker;
use crate::symbols::Def;
use crate::ty::{AssetKind, Ty};

/// The tilesets and maps of one file.
#[derive(Default)]
pub(crate) struct TileIndex<'a> {
    /// Each tileset's kinds, in declaration order.
    kinds: HashMap<&'a str, Vec<&'a str>>,
    /// Each map's tileset.
    map_sets: HashMap<&'a str, &'a str>,
    /// Each top-level `let` whose value is an array literal of this file's
    /// maps alone, with those maps in order.
    map_arrays: HashMap<&'a str, Vec<&'a str>>,
    /// Every map this file declares.
    maps: HashSet<&'a str>,
}

impl<'a> TileIndex<'a> {
    /// Each tileset's kinds, in declaration order (the elaborator's tile
    /// kinds, core_lang/elab/asset_members.rs).
    pub(crate) fn tileset_kinds(&self) -> &HashMap<&'a str, Vec<&'a str>> {
        &self.kinds
    }

    /// Each map's tileset, where it is known (the elaborator's `tile_at`
    /// and `settile`, core_lang/elab/tile_calls.rs).
    pub(crate) fn map_tilesets(&self) -> &HashMap<&'a str, &'a str> {
        &self.map_sets
    }

    pub(crate) fn build(parse: &'a ldh_syntax::Parse) -> Self {
        let mut index = TileIndex::default();
        let mut legends: Vec<(&'a str, Vec<&'a str>)> = Vec::new();
        // Each kind's tilesets, so a map asks only those of its first kind.
        let mut sets_of: HashMap<&'a str, Vec<&'a str>> = HashMap::new();
        let mut lists: Vec<(&'a str, Vec<&'a str>)> = Vec::new();
        for item in parse.file().items() {
            let words = item.item_words();
            let Some(name) = item.name().map(|n| n.text) else {
                continue;
            };
            match item.kind {
                ItemKind::Tiles => {
                    let kinds: Vec<&'a str> = words
                        .iter()
                        .skip(2)
                        .map(|w| w.text)
                        .filter(|w| *w != "from")
                        .collect();
                    for k in &kinds {
                        sets_of.entry(k).or_default().push(name);
                    }
                    index.kinds.insert(name, kinds);
                }
                ItemKind::Const => {
                    if let Some(names) = item
                        .binding()
                        .and_then(|b| b.init())
                        .and_then(crate::map_types::listed_names)
                    {
                        lists.push((name, names));
                    }
                }
                ItemKind::Map => {
                    index.maps.insert(name);
                    if let Some(at) = words.iter().position(|w| w.text == "tiles")
                        && let Some(set) = words.get(at + 1)
                    {
                        index.map_sets.insert(name, set.text);
                    } else {
                        let kinds = legend_kinds(item.syntax(), item.source_text());
                        if !kinds.is_empty() {
                            legends.push((name, kinds));
                        }
                    }
                }
                _ => {}
            }
        }
        // The one tileset that declares every kind of the legend (09: a
        // legend's kinds are one tileset's); none, or two that both do
        // (kinds are an enum per tileset, so names may repeat), leave the
        // map's kind untyped (review rv18 F4).
        for (map, kinds) in legends {
            let mut fits = sets_of.get(kinds[0]).into_iter().flatten().filter(|s| {
                index
                    .kinds
                    .get(*s)
                    .is_some_and(|ks| kinds.iter().all(|k| ks.contains(k)))
            });
            if let (Some(set), None) = (fits.next(), fits.next()) {
                index.map_sets.insert(map, set);
            }
        }
        for (name, elems) in lists {
            if !elems.is_empty() && elems.iter().all(|e| index.maps.contains(e)) {
                index.map_arrays.insert(name, elems);
            }
        }
        index
    }

    /// Map `name`'s tileset, where it is known.
    pub(crate) fn map_set(&self, name: &str) -> Option<&'a str> {
        self.map_sets.get(name).copied()
    }

    /// The maps top-level `let` `name`'s array literal names, where it
    /// names this file's maps alone.
    pub(crate) fn map_array(&self, name: &str) -> Option<&[&'a str]> {
        self.map_arrays.get(name).map(Vec::as_slice)
    }
}

/// The tile kinds a map's legend names, each entry's first word: `empty`
/// in `'@': empty spawn Hero`, none in `'w': spawn Walker`.
fn legend_kinds<'a>(item: &'a ldh_syntax::SyntaxNode, source: &'a str) -> Vec<&'a str> {
    item.descendants()
        .into_iter()
        .filter(|d| d.kind == NodeKind::LegendEntry)
        .filter_map(|d| {
            let first = Node::new(d, source).words().next()?;
            (!matches!(first.text, "spawn" | "point")).then_some(first.text)
        })
        .collect()
}

impl<'a> Checker<'a, '_> {
    /// This file's index, built at the first tile kind typed, or handed
    /// over by the event pre-pass, which builds one per file for all the
    /// checkers it makes (review rv18 F6).
    pub(crate) fn tile_index(&self) -> &TileIndex<'a> {
        self.tiles
            .get_or_init(|| std::rc::Rc::new(TileIndex::build(self.parse)))
    }

    /// `ts.wall`: a kind of tileset `set`, typed `ts.Tile`; a name the
    /// tileset does not declare is D-UNKNOWN-NAME. Unknown where the
    /// tileset is declared in another file.
    pub(crate) fn tileset_member(&mut self, set: &str, member: Name<'a>) -> Ty {
        let Some(kinds) = self.tile_index().kinds.get(set) else {
            return Ty::Unknown;
        };
        if kinds.contains(&member.text) {
            return Ty::Tile(set.to_owned());
        }
        let kinds = kinds.clone();
        self.unknown_field(set, &kinds, member);
        Ty::Unknown
    }

    /// D-TYPE-MISMATCH where `call` (`tile_at`, `settile`, `props_at`) is
    /// given a whole top-level `let` array of maps as its map, as
    /// `tile_at(5, 0, 0)` is refused (review rv21 F6). Such a `let` is
    /// untyped, so the argument's own check cannot see it.
    pub(crate) fn array_as_map(&mut self, call: &str, args: &[Arg<'a>]) {
        let arg = args
            .iter()
            .find(|a| a.label().is_some_and(|l| l.text == "m"))
            .or_else(|| args.first().filter(|a| a.label().is_none()));
        let Some(v @ Expr::Name(n)) = arg.and_then(|a| a.value()) else {
            return;
        };
        let Some(name) = n.name().map(|w| w.text) else {
            return;
        };
        if self.local(name).is_some()
            || self.owner_field(name).is_some()
            || self.syms.def(name) != Some(Def::Const)
            || self.syms.global(name).is_some_and(|t| *t != Ty::Unknown)
        {
            return;
        }
        let Some(len) = self
            .tile_index()
            .map_array(name)
            .and_then(|m| u32::try_from(m.len()).ok())
        else {
            return;
        };
        // Built here, not by check_mismatch, which leaves every array
        // unjudged against a non-array (mismatch.rs: element types are not
        // compared yet).
        // The array of its maps' handles (map_types.rs), as the elaborator
        // names it: `forest.Map[2]`, or `map[2]` for two tilesets' maps.
        let got = self
            .map_array_ty(name)
            .unwrap_or_else(|| Ty::Array(Box::new(Ty::Asset(AssetKind::Map)), Some(len)))
            .to_string();
        let place = format!("argument m of {call}");
        let (start, end) = v.syntax().range();
        let d = self
            .diagnostic(
                Code::TypeMismatch,
                start,
                end,
                &[
                    ("want", "map"),
                    ("place", &place),
                    ("got", &got),
                    ("expr", v.syntax().text()),
                ],
            )
            .with_remedy("write a value of map, or change the declaration");
        self.out.diags.push(d);
    }

    /// The tileset of the map handle a call (`tile_at`, `settile`) is
    /// given, its `m` argument by label or first, whose type is `set.Map`
    /// (map_types.rs); none for a handle of any tileset, which
    /// D-TILE-AT-TILESETS refuses where the program has several
    /// (tile_handles.rs).
    fn handle_tileset(args: &[Arg<'a>], arg_types: &[Ty]) -> Option<String> {
        let at = args
            .iter()
            .position(|a| a.label().is_some_and(|l| l.text == "m"))
            .or_else(|| args.first().filter(|a| a.label().is_none()).map(|_| 0))?;
        match arg_types.get(at)? {
            Ty::Map(set) => Some(set.clone()),
            _ => None,
        }
    }

    /// The result of `tile_at(m, cx, cy)`: a kind of the handle's tileset.
    pub(crate) fn tile_at_type(&self, args: &[Arg<'a>], arg_types: &[Ty]) -> Ty {
        Self::handle_tileset(args, arg_types).map_or(Ty::Unknown, Ty::Tile)
    }

    /// `settile(m, x, y, tile)`: the tile must be a kind of the handle's
    /// tileset (rulings ▸ Forty-third round 3, Sixty-seventh round 9).
    pub(crate) fn settile_tile(&mut self, args: &[Arg<'a>], arg_types: &[Ty]) {
        let (Some(set), Some(tile), Some(got)) = (
            Self::handle_tileset(args, arg_types),
            args.get(3).and_then(|a| a.value()),
            arg_types.get(3),
        ) else {
            return;
        };
        self.check_mismatch(&Ty::Tile(set), got, tile, "argument tile of settile");
    }
}

impl<'a> crate::symbols::Symbols<'a> {
    /// The built-in record `TileProps`, `props_at`'s result (rulings ▸
    /// Forty-fourth round 2): a `bool` for each of 05's five standard
    /// properties and each name any tileset's `tileprops` declares, in that
    /// order. A program's own `TileProps` is refused (declared_twice.rs).
    pub(crate) fn tile_props(&mut self, files: &'a [ldh_syntax::Parse]) {
        let mut names: Vec<&'a str> = crate::builtins::STANDARD_PROPS.to_vec();
        let mut seen: std::collections::HashSet<&'a str> = names.iter().copied().collect();
        for f in files {
            for item in f
                .file()
                .items()
                .filter(|i| i.kind == ldh_syntax::ast::ItemKind::Tileprops)
            {
                let source = item.source_text();
                for prop in item.syntax().descendants() {
                    if prop.kind != ldh_syntax::NodeKind::Prop {
                        continue;
                    }
                    let node = ldh_syntax::ast::Node::new(prop, source);
                    if let Some(w) = node.words().next()
                        && seen.insert(w.text)
                    {
                        names.push(w.text);
                    }
                }
            }
        }
        let fields = names
            .into_iter()
            .map(|name| crate::symbols::FieldSig {
                name,
                ty: Ty::Bool,
                marked: false,
                defaulted: true,
            })
            .collect();
        self.records.insert(crate::symbols::TILE_PROPS, fields);
    }
}
