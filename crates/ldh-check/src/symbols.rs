//! The program's declarations, collected from every file before any body
//! is checked, so a name may be used before (or in another file than) its
//! declaration: one namespace for items (03 ▸ Scopes and names).

use std::collections::HashMap;

use ldh_syntax::Parse;
use ldh_syntax::ast::{Item, ItemKind, Name};

use crate::std_modules::StdModule;
use crate::ty::{AssetKind, IntTy, Ty};

/// The built-in record `props_at` returns (symbols.rs ▸ `tile_props`).
pub(crate) const TILE_PROPS: &str = "TileProps";

/// What a top-level name declares.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Def {
    /// A program-wide `var`.
    Var,
    /// A top-level `let`: a compile-time constant in ROM.
    Const,
    Fn,
    Proc,
    Task,
    Record,
    Union,
    Enum,
    Protocol,
    Kind,
    Scene,
    Pool,
    Table,
    Asset(AssetKind),
    Rng,
    /// A raster schedule, `raster NAME target { … }`.
    Raster,
    /// An event declared with its payload, `event struck(dmg: u8)` (rulings ▸
    /// Eighty-first round 4): named by `emit` and `on`, never a value.
    Event,
    /// A module brought in by `use std.m` (named `m`). An embedded one's
    /// items are declared as `m.item` beside it (std_modules.rs); a module
    /// ldh-std does not embed has untyped members.
    Module,
    /// A name brought in by `use std.m { X }`.
    Imported,
}

impl Def {
    pub fn is_callable(self) -> bool {
        matches!(self, Def::Fn | Def::Proc | Def::Task)
    }
}

/// A field of a record, an owner or a protocol, or a parameter.
#[derive(Debug, Clone)]
pub struct FieldSig<'a> {
    pub name: &'a str,
    pub ty: Ty,
    /// `inout` for a parameter; `let` (read-only) for a protocol field.
    pub marked: bool,
    /// Declared with a default, so a call or construction may leave it out.
    pub defaulted: bool,
}

/// A union variant and its payload fields.
#[derive(Debug, Clone)]
pub struct VariantSig<'a> {
    pub name: &'a str,
    pub fields: Vec<FieldSig<'a>>,
}

/// An actor kind.
#[derive(Debug, Clone, Default)]
pub struct KindSig<'a> {
    pub fields: Vec<FieldSig<'a>>,
    pub conforms: Vec<&'a str>,
    /// Every pool of the kind, in declaration order; empty for a kind
    /// with no pool. A kind may have several (04 Revision 141), and every
    /// kind has a single slot besides (question 632 (a)).
    pub pools: Vec<&'a str>,
    /// The sprite it is drawn with (`sprite hero`), whose frames and
    /// animations its body names bare (03 ▸ Asset handles).
    pub sprite: Option<&'a str>,
}

impl<'a> KindSig<'a> {
    /// Whether the kind conforms to `protocol`: one its `conforms` lists,
    /// or the root `Actor`, which every kind conforms to and none lists.
    pub fn conforms_to(&self, protocol: &str) -> bool {
        protocol == "Actor" || self.conforms.contains(&protocol)
    }

    /// Whether the kind has a pool, so its name names no one actor (03:44).
    pub fn pooled(&self) -> bool {
        !self.pools.is_empty()
    }

    /// Whether the kind has member `m`: a field of its own or the root
    /// `Actor`'s, as the elaborator finds one (elab/fields.rs).
    pub fn has_member(&self, m: &str) -> bool {
        crate::builtins::ACTOR_FIELDS.contains(&m) || self.fields.iter().any(|f| f.name == m)
    }

    /// The pool a message names for the kind: its first declared.
    pub fn named_pool(&self) -> Option<&'a str> {
        self.pools.first().copied()
    }
}

/// A pool: its kind, its capacity where written as a number, and whether
/// it is declared `recycle` (04 §3 ▸ Recycling pools).
#[derive(Debug, Clone, Copy)]
pub struct PoolSig<'a> {
    pub kind: &'a str,
    pub capacity: Option<u32>,
    pub recycle: bool,
}

/// A table: its row record, how many rows it has (every row is written
/// in its body, 02 ▸ the grammar's `table`), and their names, the members
/// of its row type (question 300).
#[derive(Debug, Clone)]
pub struct TableSig<'a> {
    pub row: &'a str,
    /// The array length a use of the table has.
    pub rows: Option<u32>,
    pub names: Vec<&'a str>,
    /// The first row written with no name, from 0: a bare hole of the row
    /// type has no name to show there (D-HOLE-ROW-UNNAMED).
    pub first_unnamed: Option<u32>,
}

/// A callable's signature.
#[derive(Debug, Clone)]
pub struct CallableSig<'a> {
    pub def: Def,
    pub params: Vec<FieldSig<'a>>,
    pub ret: Ty,
}

/// Every declaration in the program.
#[derive(Debug, Default, Clone)]
pub struct Symbols<'a> {
    pub defs: HashMap<&'a str, Def>,
    pub globals: HashMap<&'a str, Ty>,
    pub callables: HashMap<&'a str, CallableSig<'a>>,
    pub records: HashMap<&'a str, Vec<FieldSig<'a>>>,
    pub unions: HashMap<&'a str, Vec<VariantSig<'a>>>,
    pub enums: HashMap<&'a str, Vec<&'a str>>,
    pub protocols: HashMap<&'a str, Vec<FieldSig<'a>>>,
    pub kinds: HashMap<&'a str, KindSig<'a>>,
    pub scenes: HashMap<&'a str, Vec<FieldSig<'a>>>,
    /// Each declared event's payload, in order (rulings ▸ Eighty-first
    /// round 4); an event no item declares carries no values.
    pub events: HashMap<&'a str, Vec<FieldSig<'a>>>,
    /// Each pool's kind, capacity and recycling.
    pub pools: HashMap<&'a str, PoolSig<'a>>,
    /// Each table's row record and row count.
    pub tables: HashMap<&'a str, TableSig<'a>>,
    /// Each parted sprite's parts, in order (parts.rs).
    pub sprite_parts: HashMap<&'a str, Vec<crate::parts::PartSig<'a>>>,
    /// Each sprite's frames and animations, indexed by name (parts.rs): a
    /// bare name inside an actor asks it once per use (review rv14 L4).
    pub sprite_looks: HashMap<&'a str, HashMap<&'a str, crate::parts::Look>>,
    /// The maps declared `double`, each with a read-only `pending`.
    pub double_maps: std::collections::HashSet<&'a str>,
    /// The fonts declared `variable` (02 ▸ Fonts), which may not stand
    /// where only a fixed font may (04 §7 ▸ Fonts in text).
    pub variable_fonts: std::collections::HashSet<&'a str>,
    /// The fonts declared `fixed`, in declaration order.
    pub fixed_fonts: Vec<&'a str>,
    /// The tilesets the program declares (`tiles`; an `animtiles` is an
    /// asset of the same kind and no tileset), in declaration order:
    /// whether bare `map` names one (map_types.rs).
    pub tilesets: Vec<&'a str>,
    /// The game's tilesets' kinds and maps' tilesets, from every file
    /// (tiles.rs); shared, as `maps` is.
    pub tiles: std::sync::Arc<crate::tiles::TileIndex<'a>>,
    /// The game's maps, from every file (map_types.rs); behind a pointer,
    /// off frames, and shared, so a file's own view of the symbols
    /// (use_scope.rs) copies none of them.
    pub maps: std::sync::Arc<crate::map_types::GameMaps<'a>>,
    /// Each embedded std module the program uses, by the name it is
    /// reached by; its items are in the maps above as `m.item`
    /// (std_modules.rs).
    pub modules: HashMap<&'a str, &'static StdModule>,
    /// Each name a selective import brings (`use std.sound { pulse }`): every
    /// module that brings it, as (written path, the name it is reached by),
    /// sorted; two or more is D-AMBIGUOUS-NAME at a use (imports.rs). One
    /// map, not two: a field more in `Symbols`, live in `check`'s frame
    /// under the whole walk, overflowed tests/review_probes2.rs.
    pub imports: HashMap<&'a str, Vec<(String, &'a str)>>,
    /// The items `declare` refused, a name an earlier item declared, by
    /// their node's address: never filled in, and their bodies never
    /// walked, since each would be read against the first declaration
    /// (review rv19 L2).
    refused: std::collections::HashSet<usize>,
}

/// A written type that does not resolve: the error and where.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TypeError<'a> {
    Unknown {
        name: &'a str,
        start: usize,
        end: usize,
    },
    /// `T?` on a value type (D-OPTIONAL-VALUE): T's text and where.
    OptionalValue {
        text: &'a str,
        start: usize,
        end: usize,
    },
}

mod fill;
mod resolve;

impl<'a> Symbols<'a> {
    /// Collects the declarations of `files`.
    pub fn collect(files: &'a [Parse]) -> Self {
        let mut s = Symbols::default();
        // The menu's one result type (04 ▸ 9. Menus), declared first, so a
        // program's own `Choice` is a second declaration, refused
        // (D-SHADOWS-BUILTIN, declared_twice.rs) and never meant.
        s.defs.insert("Choice", Def::Union);
        let index = FieldSig {
            name: "index",
            ty: Ty::Int(IntTy::U8),
            marked: false,
            defaulted: false,
        };
        let pick = VariantSig {
            name: "Pick",
            fields: vec![index],
        };
        let back = VariantSig {
            name: "Back",
            fields: Vec::new(),
        };
        s.unions.insert("Choice", vec![pick, back]);
        // `Dir` and `TileProps` likewise (question 181): a program's own is
        // refused, and the program's uses of the name go quiet
        // (quiet_built_in_type).
        s.defs.insert("Dir", Def::Enum);
        s.enums.insert("Dir", vec!["up", "down", "left", "right"]);
        s.defs.insert(TILE_PROPS, Def::Record);
        let items: Vec<Item<'a>> = files
            .iter()
            .flat_map(|f| f.file().items().collect::<Vec<_>>())
            .collect();
        // A name declared twice means its first declaration, whatever the
        // kinds and their order (rulings ▸ Forty-fourth round 1): a later
        // one is refused (declared_twice.rs) and never filled in.
        let mut kept: Vec<&Item<'a>> = Vec::new();
        for item in &items {
            if s.declare(item) {
                kept.push(item);
            } else {
                s.refused.insert(node_address(item));
                s.quiet_built_in_type(item);
            }
        }
        let items = kept;
        s.tile_props(files);
        s.tiles = std::sync::Arc::new(crate::tiles::TileIndex::build(files));
        s.maps = std::sync::Arc::new(crate::map_types::GameMaps::collect(files));
        // Sprites, tables and pools first: any written type may name a
        // part's enum, `lead.Hat`, a table's row or index, `foes.Row`
        // (review rv26 F3), or a pool's index, `rocks.Index` (rulings ▸
        // Eighty-third round 3); none's own facts depend on another
        // item's (a pool's capacity is a literal, or a constant folded from
        // the files alone).
        let (sprites, rest): (Vec<_>, Vec<_>) = items
            .into_iter()
            .partition(|i| matches!(i.kind, ItemKind::Sprite | ItemKind::Table | ItemKind::Pool));
        // Then the globals, since a written type may name an array's typed
        // index, `foes.Index` (typed_index.rs), wherever the array stands;
        // twice, for a global whose own type is another's index.
        let (globals, rest): (Vec<_>, Vec<_>) = rest
            .into_iter()
            .partition(|i: &&Item<'a>| matches!(i.kind, ItemKind::Var | ItemKind::Const));
        let globals_again = globals.clone();
        // A pool's capacity named by a constant takes the constant's
        // folded value, folded only for such a pool.
        let mut folded = None;
        for item in sprites
            .into_iter()
            .chain(globals)
            .chain(globals_again)
            .chain(rest)
        {
            s.fill(item);
            let unsized_pool = item.kind == ItemKind::Pool
                && item
                    .name()
                    .and_then(|n| s.pools.get(n.text))
                    .is_some_and(|p| p.capacity.is_none());
            if unsized_pool {
                let f = folded.get_or_insert_with(|| {
                    let f = crate::const_values::index(files);
                    let typed: HashMap<&str, i64> = f.typed_integers().collect();
                    (f, typed)
                });
                s.constant_capacity(item, |k| f.0.literal(k).or_else(|| f.1.get(k).copied()));
            }
        }
        s
    }

    /// Where refused `item` is a program's own `Choice`, `Dir` or
    /// `TileProps` (D-SHADOWS-BUILTIN, declared_twice.rs), the program's
    /// uses of the name go quiet: one diagnostic for the one mistake
    /// (rulings ▸ Forty-seventh round 2, question 233). The name is then
    /// held as a name whose facts are not known, as an imported one is, so
    /// a written `Dir`, `Dir.north` and `.north` against it are untyped and
    /// draw nothing; a built-in's own value (`dir_of`) keeps its type.
    fn quiet_built_in_type(&mut self, item: &Item<'a>) {
        for name in declared_names(item) {
            if crate::builtins::BUILT_IN_TYPES.contains(&name.text) {
                self.defs.insert(name.text, Def::Imported);
            }
        }
    }

    /// Whether `item` was refused for a name an earlier item declared.
    pub fn refused(&self, item: &Item<'_>) -> bool {
        self.refused.contains(&node_address(item))
    }

    pub fn def(&self, name: &str) -> Option<Def> {
        self.defs.get(name).copied()
    }

    pub fn global(&self, name: &str) -> Option<&Ty> {
        self.globals.get(name)
    }

    pub fn callable(&self, name: &str) -> Option<&CallableSig<'a>> {
        self.callables.get(name)
    }

    /// Declares `item`'s names; false for an item whose name an earlier
    /// item (or a built-in type, or a module's reach) already declared,
    /// which is refused and never filled in. A name brought in by `use m {
    /// x }` gives way to a declaration in either order (question 155).
    fn declare(&mut self, item: &Item<'a>) -> bool {
        if item.kind == ItemKind::Use {
            let words = item.item_words();
            // `use std.m { X, Y }`: the item's own words after `use` (the
            // path's words are its child's). A name the program declares
            // too means the declaration, whichever comes first; the pair is
            // D-MEMBER-TWICE (imports.rs, question 155).
            for w in words.iter().skip(1) {
                self.defs.entry(w.text).or_insert(Def::Imported);
            }
            let path = use_path(item);
            if let Some(last) = path.last() {
                for w in words.iter().skip(1) {
                    self.note_import(w.text, path.join("."), last);
                }
                // A declaration of the reach's name, earlier, keeps it.
                if matches!(
                    self.defs.get(last),
                    None | Some(Def::Imported | Def::Module)
                ) {
                    self.defs.insert(last, Def::Module);
                }
                if let Some(m) = ldh_std::Module::from_path(&path.join(".")) {
                    self.import(last, crate::std_modules::std_module(m));
                }
            }
            return true;
        }
        let Some(def) = item_def(item) else {
            return true;
        };
        if item.sfx_tone().is_some() {
            self.reach_std_sound();
        }
        let mut first = false;
        for name in declared_names(item) {
            if matches!(self.defs.get(name.text), None | Some(Def::Imported)) {
                self.defs.insert(name.text, def);
                first = true;
                if item.kind == ItemKind::Tiles {
                    self.tilesets.push(name.text);
                }
            }
        }
        first
    }

    /// Whether `kind` is the kind written for declared pool `pool` and is
    /// no actor kind, so the pool is refused (elab/pool_kind.rs) and a
    /// spawn of `kind` into it is that fault, reported there (review
    /// rv77b F1).
    pub fn refused_pool_kind(&self, pool: &str, kind: &str) -> bool {
        self.def(pool) == Some(Def::Pool)
            && self
                .pools
                .get(pool)
                .is_some_and(|p| p.kind == kind && !self.kinds.contains_key(kind))
    }

    /// The payload variants named `name`, in any union: (union, variant).
    pub fn payload_variants(&self, name: &str) -> Vec<(&'a str, &VariantSig<'a>)> {
        let mut out: Vec<_> = self
            .unions
            .iter()
            .flat_map(|(u, vs)| vs.iter().map(move |v| (*u, v)))
            .filter(|(_, v)| v.name == name && !v.fields.is_empty())
            .collect();
        out.sort_by_key(|(u, _)| *u);
        out
    }
}

fn item_source<'a>(item: &Item<'a>) -> &'a str {
    item.source_text()
}

pub(crate) fn use_path<'a>(item: &Item<'a>) -> Vec<&'a str> {
    item.syntax()
        .nodes()
        .find(|n| n.kind == ldh_syntax::NodeKind::Path)
        .map(|p| {
            p.significant_tokens()
                .filter(|t| t.kind == ldh_syntax::TokenKind::Ident)
                .map(|t| t.text(item_source(item)))
                .collect()
        })
        .unwrap_or_default()
}

/// What a top-level item other than a `use` declares; None for one that
/// declares no name (a test, a manifest).
fn item_def(item: &Item<'_>) -> Option<Def> {
    Some(match item.kind {
        ItemKind::Var => Def::Var,
        ItemKind::Const => Def::Const,
        ItemKind::Fn => Def::Fn,
        ItemKind::Proc => Def::Proc,
        ItemKind::Task => Def::Task,
        ItemKind::Asm => match item.item_words().get(1).map(|w| w.text) {
            Some("fn") => Def::Fn,
            _ => Def::Proc,
        },
        ItemKind::Record => Def::Record,
        ItemKind::Union => Def::Union,
        ItemKind::Enum => Def::Enum,
        ItemKind::Protocol => Def::Protocol,
        ItemKind::Actor => Def::Kind,
        ItemKind::Scene => Def::Scene,
        ItemKind::Pool => Def::Pool,
        ItemKind::Table => Def::Table,
        ItemKind::Rng => Def::Rng,
        ItemKind::Raster => Def::Raster,
        ItemKind::Event => Def::Event,
        ItemKind::Sprite => Def::Asset(AssetKind::Sprite),
        ItemKind::Tiles | ItemKind::Animtiles => Def::Asset(AssetKind::Tiles),
        ItemKind::Palette => Def::Asset(AssetKind::Palette),
        ItemKind::Song => Def::Asset(AssetKind::Song),
        ItemKind::Map => Def::Asset(AssetKind::Map),
        ItemKind::Picture => Def::Asset(AssetKind::Picture),
        ItemKind::Canvas => Def::Asset(AssetKind::Canvas),
        ItemKind::Font => Def::Asset(AssetKind::Font),
        ItemKind::Sfx => Def::Asset(AssetKind::Sfx),
        _ => return None,
    })
}

/// An item's identity for the whole check: its node's address, which the
/// parses, borrowed throughout, keep fixed.
fn node_address(item: &Item<'_>) -> usize {
    std::ptr::from_ref(item.syntax()) as usize
}

/// The names top-level item `item` declares, a `use` none: one, or for
/// `sfx a b c from "file"` several, the words before its `from` (09 ▸
/// Assets; the parser takes the first word as a name whatever it is).
pub(crate) fn declared_names<'a>(item: &Item<'a>) -> Vec<Name<'a>> {
    if item.kind == ItemKind::Use || item_def(item).is_none() {
        return Vec::new();
    }
    if item.kind == ItemKind::Sfx {
        let words = item.item_words();
        let first = words.get(1).copied();
        let rest = words.into_iter().skip(2).take_while(|w| w.text != "from");
        return first.into_iter().chain(rest).collect();
    }
    item.name().into_iter().collect()
}
