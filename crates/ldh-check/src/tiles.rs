//! Tile kinds typed by their tileset (03 ▸ Asset handles): a tileset's
//! members, `tile_at`'s result and `settile`'s tile (05 ▸ Maps; rulings ▸
//! Twelfth round 4 and 8, Forty-third round 3).
//!
//! A map's tileset is the one its `tiles NAME` option names, or else the
//! one tileset that declares every tile kind of its legend (09 ▸ the
//! checker rejects a kind from another tileset in a map's legend); where
//! none or several do, its kind is Unknown. Only the file being
//! checked is read, so a map or tileset declared in another file of the
//! game leaves the kind Unknown, the silent side. A map handle the call
//! does not name (a parameter, `Level.map`, `level()`) is Unknown too:
//! whether the maps it can hold share a tileset is D-TILE-AT-TILESETS's
//! analysis (tile_handles.rs), which runs after the walk and so does not
//! type the result. A whole top-level `let` array of maps given as the map
//! is D-TYPE-MISMATCH ([`Checker::array_as_map`]).

use std::collections::{HashMap, HashSet};

use ldh_diag::Code;
use ldh_syntax::NodeKind;
use ldh_syntax::ast::{Arg, Expr, ItemKind, Name, Node, exprs_of};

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
    /// maps alone, with its length.
    map_arrays: HashMap<&'a str, u32>,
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
        let mut maps: HashSet<&'a str> = HashSet::new();
        let mut lists: Vec<(&'a str, Vec<Option<&'a str>>)> = Vec::new();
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
                    if let Some(Expr::List(l)) = item.binding().and_then(|b| b.init()) {
                        let names = exprs_of(l.0)
                            .map(|e| match e {
                                Expr::Name(n) => n.name().map(|w| w.text),
                                _ => None,
                            })
                            .collect();
                        lists.push((name, names));
                    }
                }
                ItemKind::Map => {
                    maps.insert(name);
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
            if !elems.is_empty()
                && elems.iter().all(|e| e.is_some_and(|e| maps.contains(e)))
                && let Ok(len) = u32::try_from(elems.len())
            {
                index.map_arrays.insert(name, len);
            }
        }
        index
    }

    /// Map `name`'s tileset, where it is known.
    pub(crate) fn map_set(&self, name: &str) -> Option<&'a str> {
        self.map_sets.get(name).copied()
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

    /// The tileset of the map a call names as its first argument, where the
    /// argument is a map's declared name.
    fn map_tileset(&self, args: &[Arg<'a>]) -> Option<String> {
        let Some(Expr::Name(n)) = args.first().and_then(|a| a.value()) else {
            return None;
        };
        let name = n.name()?.text;
        if self.local(name).is_some()
            || self.owner_field(name).is_some()
            || self.syms.def(name) != Some(Def::Asset(AssetKind::Map))
        {
            return None;
        }
        self.tile_index()
            .map_sets
            .get(name)
            .map(|s| (*s).to_owned())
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
        let Some(len) = self.tile_index().map_arrays.get(name).copied() else {
            return;
        };
        // Built here, not by check_mismatch, which leaves every array
        // unjudged against a non-array (mismatch.rs: element types are not
        // compared yet).
        let got = Ty::Array(Box::new(Ty::Asset(AssetKind::Map)), Some(len)).to_string();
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

    /// The result of `tile_at(m, cx, cy)`: the kind of `m`'s tileset, where
    /// the call names the map.
    pub(crate) fn tile_at_type(&self, args: &[Arg<'a>]) -> Ty {
        self.map_tileset(args).map_or(Ty::Unknown, Ty::Tile)
    }

    /// `settile(m, x, y, tile)`: the tile must be a kind of `m`'s tileset,
    /// where the call names the map (rulings ▸ Forty-third round 3).
    pub(crate) fn settile_tile(&mut self, args: &[Arg<'a>], arg_types: &[Ty]) {
        let (Some(set), Some(tile), Some(got)) = (
            self.map_tileset(args),
            args.get(3).and_then(|a| a.value()),
            arg_types.get(3),
        ) else {
            return;
        };
        self.check_mismatch(&Ty::Tile(set), got, tile, "argument tile of settile");
    }
}
