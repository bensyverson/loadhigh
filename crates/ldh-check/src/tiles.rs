//! Tile kinds typed by their tileset (03 ▸ Asset handles): a tileset's
//! members, `tile_at`'s result and `settile`'s tile (05 ▸ Maps; rulings ▸
//! Twelfth round 4 and 8, Forty-third round 3).
//!
//! A map's tileset is the one its `tiles NAME` option names, or else the
//! one tileset that declares every tile kind of its legend (09 ▸ the
//! checker rejects a kind from another tileset in a map's legend); where
//! none or several do, the map has no known tileset, and its name is a
//! bare `map` (map_types.rs). Every file of the game is read: a map's
//! tileset may be declared in any file, and `ts.wall` is typed in any
//! (review rv60 F1, F2). `tile_at` and `settile`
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

use crate::arg_binding::param_for;
use crate::check::Checker;
use crate::symbols::{Def, FieldSig};
use crate::ty::{AssetKind, Ty};

/// The tilesets and maps of the game, read from every file
/// (`Symbols::tiles`).
#[derive(Debug, Default)]
pub struct TileIndex<'a> {
    /// Each tileset's kinds, in declaration order.
    kinds: HashMap<&'a str, Vec<&'a str>>,
    /// Each map's tileset.
    map_sets: HashMap<&'a str, &'a str>,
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

    /// The index of every file of the game: a name declared twice keeps
    /// its first declaration (03 ▸ Modules).
    pub(crate) fn build(files: &'a [ldh_syntax::Parse]) -> Self {
        let mut index = TileIndex::default();
        let mut legends: Vec<(&'a str, Vec<&'a str>)> = Vec::new();
        // Each kind's tilesets, so a map asks only those of its first kind.
        let mut sets_of: HashMap<&'a str, Vec<&'a str>> = HashMap::new();
        let mut options: Vec<(&'a str, &'a str)> = Vec::new();
        let mut maps: HashSet<&'a str> = HashSet::new();
        for item in files.iter().flat_map(file_items) {
            let Some(name) = item.name().map(|n| n.text) else {
                continue;
            };
            match item.kind {
                ItemKind::Tiles if !index.kinds.contains_key(name) => {
                    let kinds: Vec<&'a str> = item
                        .item_words()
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
                ItemKind::Map if maps.insert(name) => {
                    if let Some(set) = tiles_option(&item) {
                        options.push((name, set));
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
        // The tileset a map's `tiles NAME` names, declared in any file; a
        // name that is no tileset gives the map none (review rv60 F2).
        for (map, set) in options {
            if index.kinds.contains_key(set) {
                index.map_sets.insert(map, set);
            }
        }
        // The one tileset that declares every kind of the legend (09: a
        // legend's kinds are one tileset's); none, or two that both do
        // (kinds are an enum per tileset, so names may repeat), leave the
        // map with no known tileset (review rv18 F4).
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
        index
    }
}

/// The items of one file.
fn file_items(parse: &ldh_syntax::Parse) -> Vec<ldh_syntax::ast::Item<'_>> {
    parse.file().items().collect()
}

/// The tileset map `item`'s `tiles NAME` option names: an option is a
/// `MapOpt` node of its own, so its words are not the item's.
fn tiles_option<'a>(item: &ldh_syntax::ast::Item<'a>) -> Option<&'a str> {
    tiles_option_name(item).map(|w| w.text)
}

/// The name map `item`'s `tiles NAME` option writes, with its token.
pub(crate) fn tiles_option_name<'a>(item: &ldh_syntax::ast::Item<'a>) -> Option<Name<'a>> {
    Node::new(item.syntax(), item.source_text())
        .children()
        .filter(|c| c.kind() == NodeKind::MapOpt)
        .find_map(|c| {
            let mut words = c.words();
            (words.next()?.text == "tiles")
                .then(|| words.next())
                .flatten()
        })
}

/// D-UNKNOWN-NAME where map `item`'s `tiles NAME` names no tileset, with
/// the nearest tilesets: `forst is not declared` for a name nothing
/// declares, `tileset hero is not declared` for a declaration of another
/// kind (a sprite, an `animtiles`). The elaborator pushes it too, worded
/// alike, so the two are one (owners.rs).
pub(crate) fn tiles_option_unknown(
    syms: &crate::symbols::Symbols<'_>,
    parse: &ldh_syntax::Parse,
    item: &ldh_syntax::ast::Item<'_>,
) -> Option<ldh_diag::Diagnostic> {
    let set = tiles_option_name(item)?;
    if syms.tilesets.contains(&set.text) {
        return None;
    }
    let name = match syms.def(set.text) {
        None => set.text.to_owned(),
        Some(_) => format!("tileset {}", set.text),
    };
    let nearest = crate::nearest::closest(set.text, syms.tilesets.iter().copied()).join(", ");
    let span = parse.span(set.token.start, set.token.end());
    let d = if nearest.is_empty() {
        ldh_diag::Diagnostic::from_catalog_also(Code::UnknownName, span, &[("name", &name)])
    } else {
        ldh_diag::Diagnostic::from_catalog(
            Code::UnknownName,
            span,
            &[("name", &name), ("nearest", &nearest)],
        )
    };
    let map = item.name().map_or("", |n| n.text);
    Some(
        d.expect("08's D-UNKNOWN-NAME")
            .with_item(format!("map {map}")),
    )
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
    /// Map `item`'s `tiles NAME` option, where it names no tileset
    /// ([`tiles_option_unknown`]), its legend's kinds that are not its
    /// tileset's, and its legend's characters written twice
    /// (legend_kinds.rs).
    pub(crate) fn map_tiles_option(&mut self, item: &ldh_syntax::ast::Item<'a>) {
        let d = tiles_option_unknown(self.syms, self.parse, item);
        self.out.diags.extend(d);
        let legend = crate::legend_kinds::legend_unknown(self.syms, self.parse, item);
        self.out.diags.extend(legend);
        let twice = crate::legend_kinds::legend_twice(self.parse, item);
        self.out.diags.extend(twice);
    }

    /// `ts.wall`: a kind of tileset `set`, declared in any file, typed
    /// `ts.Tile`; a name the tileset does not declare is D-UNKNOWN-NAME.
    pub(crate) fn tileset_member(&mut self, set: &str, member: Name<'a>) -> Ty {
        let Some(kinds) = self.syms.tiles.kinds.get(set) else {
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
            .syms
            .maps
            .array(name)
            .and_then(|m| u32::try_from(m.len()).ok())
        else {
            return;
        };
        // Built here: mismatch.rs leaves every array unjudged against a
        // non-array (element types are not compared yet).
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
    /// given, its `m` argument bound as calls bind (arg_binding.rs), whose
    /// type is `set.Map` (map_types.rs); none for a handle of any tileset,
    /// which D-TILE-AT-TILESETS refuses where the program has several
    /// (tile_handles.rs).
    fn handle_tileset(
        params: &[FieldSig<'_>],
        args: &[Arg<'a>],
        arg_types: &[Ty],
    ) -> Option<String> {
        match arg_types.get(bound(params, args, "m")?)? {
            Ty::Map(set) => Some(set.clone()),
            _ => None,
        }
    }

    /// The result of `tile_at(m, cx, cy)`: a kind of the handle's tileset.
    pub(crate) fn tile_at_type(
        &self,
        params: &[FieldSig<'_>],
        args: &[Arg<'a>],
        arg_types: &[Ty],
    ) -> Ty {
        Self::handle_tileset(params, args, arg_types).map_or(Ty::Unknown, Ty::Tile)
    }

    /// `settile(m, x, y, tile)`: the tile, bound by label or position, must
    /// be a kind of the handle's tileset (rulings ▸ Forty-third round 3,
    /// Sixty-seventh round 9).
    pub(crate) fn settile_tile(
        &mut self,
        params: &[FieldSig<'_>],
        args: &[Arg<'a>],
        arg_types: &[Ty],
    ) {
        let Some(set) = Self::handle_tileset(params, args, arg_types) else {
            return;
        };
        let Some(at) = bound(params, args, "tile") else {
            return;
        };
        let (Some(tile), Some(got)) = (args[at].value(), arg_types.get(at)) else {
            return;
        };
        self.refused_value(&Ty::Tile(set), got, tile);
    }
}

/// The index of the argument that binds parameter `name`, by its label or
/// its position (arg_binding.rs ▸ param_for).
fn bound(params: &[FieldSig<'_>], args: &[Arg<'_>], name: &str) -> Option<usize> {
    (0..args.len()).find(|&i| param_for(params, args, i).is_some_and(|(_, p)| p.name == name))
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
