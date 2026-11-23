//! The declarations the elaborator reads, by ldh-ir id: what a top-level
//! name's type is, a table's row record, a kind's protocols, and each id's
//! name for messages and for the CST passes' side tables, which hold
//! today's `Ty` (part 12 ▸ The pipeline).
//!
//! The ids are placeholders until the declarations are elaborated (the
//! statements leaf builds `ldh_ir::ast::Program`): each list is the
//! symbols' names in sorted order, so an id is stable for a program.

use std::collections::HashMap;

use ldh_ir::ast::{
    AssetId, AssetKind, EnumId, GlobalId, IndexOf, IndexWidth, KindId, PoolId, ProtocolId,
    RecordId, RegisterIx, TableId, Type, UnionId,
};
use ldh_tables::Scalar;

use crate::symbols::{Def, Symbols};
use crate::ty::{self, IntTy, Ty};

/// One kind of declaration's names, by id.
#[derive(Default)]
pub(crate) struct Ids<'a> {
    names: Vec<&'a str>,
    index: HashMap<&'a str, u32>,
}

impl<'a> Ids<'a> {
    fn new(names: impl IntoIterator<Item = &'a str>) -> Self {
        let mut names: Vec<&'a str> = names.into_iter().collect();
        names.sort_unstable();
        names.dedup();
        let index = names
            .iter()
            .enumerate()
            .map(|(i, n)| (*n, i as u32))
            .collect();
        Ids { names, index }
    }

    pub fn id(&self, name: &str) -> Option<u32> {
        self.index.get(name).copied()
    }

    pub fn name(&self, id: u32) -> &'a str {
        self.names.get(id as usize).copied().unwrap_or("?")
    }

    pub fn names(&self) -> &[&'a str] {
        &self.names
    }

    /// These ids as std module `prefix` (`sound.`) names them from inside:
    /// each `sound.x` is `x` there, with its id unchanged, and wins over
    /// another declaration `x` the module cannot see (std_merge.rs).
    pub fn within(&self, prefix: &str) -> Ids<'a> {
        let names: Vec<&'a str> = self
            .names
            .iter()
            .map(|n| n.strip_prefix(prefix).unwrap_or(n))
            .collect();
        let mut index = HashMap::new();
        for (i, (n, full)) in names.iter().zip(&self.names).enumerate() {
            if n.len() != full.len() {
                index.insert(*n, i as u32);
            }
        }
        for (i, n) in names.iter().enumerate() {
            index.entry(*n).or_insert(i as u32);
        }
        Ids { names, index }
    }
}

pub(crate) struct Decls<'a, 's> {
    pub syms: &'s Symbols<'a>,
    pub enums: Ids<'a>,
    pub unions: Ids<'a>,
    pub records: Ids<'a>,
    pub protocols: Ids<'a>,
    pub kinds: Ids<'a>,
    pub globals: Ids<'a>,
    pub tables: Ids<'a>,
    pub assets: Ids<'a>,
    pub pools: Ids<'a>,
    pub scenes: Ids<'a>,
    pub callables: Ids<'a>,
    /// The `rng` streams; an id is an index into `Program::rngs`.
    pub rngs: Ids<'a>,
    /// Each typed top-level `let` of an integer type, by name, with the
    /// value const_values.rs folds for it: a constant shift count (04 §6
    /// Revision 77). Empty until [`Decls::with_constants`].
    pub constants: HashMap<&'a str, i64>,
    /// Each top-level `let` const_values.rs folds to zero, typed or not:
    /// a constant zero divisor (rulings ▸ Fiftieth round 8). Empty until
    /// [`Decls::with_constants`].
    pub zeros: std::collections::HashSet<&'a str>,
    /// Each top-level `let` whose folded value overflowed, with the type
    /// its fold overflowed in (question 401, provisional (a)). Empty until
    /// [`Decls::with_constants`].
    pub overflows: HashMap<&'a str, IntTy>,
    /// Each sprite's frames and each tileset's kinds, by name in
    /// declaration order (asset_members.rs). Empty until
    /// [`Decls::with_assets`].
    pub members: HashMap<&'a str, Vec<&'a str>>,
    /// Each member's index in [`Decls::members`] and each animation's among
    /// its sprite's, by asset and name, so a lookup is no scan of a list
    /// (reviews rv14 and rv56 F3: checking time is linear, rulings ▸
    /// Twenty-fifth round 5). Empty until [`Decls::with_assets`].
    pub member_index: super::asset_members::MemberIndex<'a>,
    /// Each map's tileset, by name, where it is known (tiles.rs ▸
    /// TileIndex). Empty until [`Decls::with_assets`].
    pub map_sets: HashMap<&'a str, &'a str>,
    /// Each picture's size in tiles, by name, where its declared size is
    /// whole tiles (asset_forms.rs ▸ picture_tiles; `blit`'s bounds,
    /// blit_bounds.rs). Empty until [`Decls::with_assets`].
    pub picture_tiles: HashMap<&'a str, ldh_ir::ast::Size>,
    /// Each canvas's declared size in pixels, by name, where both sides
    /// read as numbers (canvas_members.rs: a named canvas's `width` and
    /// `height` are constants). Empty until [`Decls::with_assets`].
    pub canvas_sizes: HashMap<&'a str, ldh_ir::ast::Size>,
    /// Each callable's pool parameters, by callable and parameter index
    /// (pool_params.rs). Empty until [`Decls::with_pool_params`].
    pub pool_params: HashMap<(&'a str, usize), super::pool_params::PoolParam>,
    /// Each sprite part, (sprite, part), whose enum is numbered after the
    /// declared enums (sprite_parts.rs).
    pub part_enums: Vec<(&'a str, &'a str)>,
    /// Each `sfx` declared inline as one tone, by name, its first
    /// declaration's (asset_members.rs; 04 §7a ▸ An inline tone): what
    /// L-SFX-VOICE-OWNED knows strikes pulse two (sfx_voice.rs). Empty
    /// until [`Decls::with_assets`].
    pub tones: std::collections::HashSet<&'a str>,
}

impl<'a, 's> Decls<'a, 's> {
    /// These declarations with `files`' typed integer constants.
    pub fn with_constants(mut self, files: &'a [ldh_syntax::Parse]) -> Self {
        let folded = crate::const_values::index(files);
        self.constants = folded.typed_integers().collect();
        self.zeros = folded.zeros().collect();
        self.overflows = folded.overflows().collect();
        self
    }

    /// Whether global `g` is a top-level `let` folded to zero.
    pub fn zero(&self, g: ldh_ir::ast::GlobalId) -> bool {
        let name = self.globals.name(g.0);
        matches!(self.syms.def(name), Some(Def::Const)) && self.zeros.contains(name)
    }

    /// The value of global `g` where it is a typed integer constant.
    pub fn constant(&self, g: ldh_ir::ast::GlobalId) -> Option<i64> {
        let name = self.globals.name(g.0);
        match self.syms.def(name) {
            Some(Def::Const) => self.constants.get(name).copied(),
            _ => None,
        }
    }

    pub fn new(syms: &'s Symbols<'a>) -> Self {
        let defs = |want: fn(Def) -> bool| {
            syms.defs
                .iter()
                .filter(move |(_, d)| want(**d))
                .map(|(n, _)| *n)
        };
        Decls {
            syms,
            enums: Ids::new(syms.enums.keys().copied()),
            unions: Ids::new(syms.unions.keys().copied()),
            records: Ids::new(syms.records.keys().copied()),
            protocols: Ids::new(syms.protocols.keys().copied().chain(["Actor"])),
            kinds: Ids::new(syms.kinds.keys().copied()),
            // A register (`reg.scx`) is `Name::Register` at its address,
            // never a global in RAM (rulings ▸ Sixty-ninth round 1).
            globals: Ids::new(
                defs(|d| matches!(d, Def::Var | Def::Const))
                    .filter(|n| ldh_std::reg::qualified(n).is_none()),
            ),
            tables: Ids::new(syms.tables.keys().copied()),
            assets: Ids::new(defs(|d| matches!(d, Def::Asset(_)))),
            pools: Ids::new(syms.pools.keys().copied()),
            scenes: Ids::new(syms.scenes.keys().copied()),
            callables: Ids::new(syms.callables.keys().copied()),
            rngs: Ids::new(defs(|d| d == Def::Rng)),
            constants: HashMap::new(),
            zeros: std::collections::HashSet::new(),
            overflows: HashMap::new(),
            members: HashMap::new(),
            member_index: Default::default(),
            map_sets: HashMap::new(),
            picture_tiles: HashMap::new(),
            canvas_sizes: HashMap::new(),
            pool_params: HashMap::new(),
            part_enums: super::sprite_parts::part_enums(syms),
            tones: std::collections::HashSet::new(),
        }
    }

    /// Top-level `let` or `var` `name`: its id and type, where the symbols
    /// hold a type ldh-ir can say.
    pub fn global(&self, name: &str) -> Option<(GlobalId, Type)> {
        let id = self.globals.id(name)?;
        Some((GlobalId(id), self.ty(self.syms.global(name)?)?))
    }

    /// The std member `name` (`reg.scx`) when it is an I/O register: its
    /// index in ldh-std's table, its access and its type.
    pub fn register(&self, name: &str) -> Option<(RegisterIx, ldh_std::reg::Access, Type)> {
        let ix = ldh_std::reg::qualified(name)?;
        let ty = self.ty(self.syms.global(name)?)?;
        Some((
            RegisterIx(ix as u32),
            ldh_std::reg::REGISTERS[ix].access,
            ty,
        ))
    }

    pub fn asset(&self, name: &str) -> Option<(AssetId, AssetKind)> {
        let Some(Def::Asset(k)) = self.syms.def(name) else {
            return None;
        };
        Some((AssetId(self.assets.id(name)?), asset_kind(k)))
    }

    /// Declared pool `name` when its kind is no actor kind, so the symbols
    /// made none (symbols.rs ▸ fill): its declaration is refused
    /// (pool_kind.rs) and every use of it is poison (review rv77b F1).
    pub fn refused_pool(&self, name: &str) -> Option<PoolId> {
        let p = self.syms.pools.get(name)?;
        if self.syms.kinds.contains_key(p.kind) {
            return None;
        }
        Some(PoolId(self.pools.id(name)?))
    }

    pub fn pool(&self, name: &str) -> Option<(PoolId, KindId)> {
        let p = self.syms.pools.get(name)?;
        Some((PoolId(self.pools.id(name)?), KindId(self.kinds.id(p.kind)?)))
    }

    /// How many values typed index `of` has: its array's elements, its
    /// table's rows or its pool's slots.
    pub fn index_len(&self, of: IndexOf) -> Option<u32> {
        match of {
            IndexOf::Global(g) => match self.syms.global(self.globals.name(g.0))? {
                Ty::Array(_, Some(n)) => Some(*n),
                _ => None,
            },
            IndexOf::Table(t) => self.syms.tables.get(self.tables.name(t.0))?.rows,
            IndexOf::Pool(p) => self.syms.pools.get(self.pools.name(p.0))?.capacity,
        }
    }

    /// Typed index `of` as a type, its width by its length (03 ▸ Arrays: a
    /// `u8` up to 256 values).
    pub fn typed_index(&self, of: IndexOf) -> Option<Type> {
        let n = self.index_len(of)?;
        let w = if n <= 256 {
            IndexWidth::U8
        } else {
            IndexWidth::U16
        };
        Some(Type::Index(of, w))
    }

    /// What today's `Ty::Index` of `name` counts, by what `name` declares.
    fn index_of(&self, name: &str) -> Option<IndexOf> {
        Some(match self.syms.def(name) {
            Some(Def::Table) => IndexOf::Table(TableId(self.tables.id(name)?)),
            Some(Def::Pool) => IndexOf::Pool(PoolId(self.pools.id(name)?)),
            _ => IndexOf::Global(GlobalId(self.globals.id(name)?)),
        })
    }

    /// The name of what typed index `of` counts.
    pub fn index_owner(&self, of: IndexOf) -> &str {
        match of {
            IndexOf::Global(g) => self.globals.name(g.0),
            IndexOf::Table(t) => self.tables.name(t.0),
            IndexOf::Pool(p) => self.pools.name(p.0),
        }
    }

    pub fn row_record(&self, t: TableId) -> Option<RecordId> {
        let sig = self.syms.tables.get(self.tables.name(t.0))?;
        self.records.id(sig.row).map(RecordId)
    }

    /// Whether kind `k` conforms to protocol `p`; every kind to `Actor`.
    pub fn conforms(&self, k: KindId, p: ProtocolId) -> bool {
        let p = self.protocols.name(p.0);
        p == "Actor"
            || self
                .syms
                .kinds
                .get(self.kinds.name(k.0))
                .is_some_and(|s| s.conforms.contains(&p))
    }

    pub fn is_root_protocol(&self, p: ProtocolId) -> bool {
        self.protocols.name(p.0) == "Actor"
    }

    /// Today's type `t` as ldh-ir's; None where it has none (Unknown, a
    /// literal's, an array of no known length).
    pub fn ty(&self, t: &Ty) -> Option<Type> {
        let boxed = |t: &Ty| self.ty(t).map(Box::new);
        Some(match t {
            // A pool, as today's checker types one: an array of its kind
            // whose length only the run time knows (expr.rs ▸ Def::Pool).
            Ty::Array(k, None) if matches!(**k, Ty::Kind(_)) => match &**k {
                Ty::Kind(n) => Type::Pool(KindId(self.kinds.id(n)?)),
                _ => return None,
            },
            Ty::Unknown | Ty::IntLit(_) | Ty::FixedLit | Ty::Tuple | Ty::Array(_, None) => {
                return None;
            }
            Ty::Unit => Type::Unit,
            Ty::Bool => Type::BOOL,
            Ty::Int(i) => Type::Scalar(int_scalar(*i)),
            Ty::Fx => Type::FX,
            Ty::Px => Type::PX,
            Ty::V2 => Type::V2,
            Ty::Vel2 => Type::Vel2,
            Ty::Text => Type::Text,
            Ty::Asset(k) => Type::Asset(asset_kind(*k)),
            Ty::Enum(n) if n == "Dir" => Type::Dir,
            Ty::Enum(n) => Type::Enum(
                self.enums
                    .id(n)
                    .map(EnumId)
                    .or_else(|| self.part_enum_id(n))?,
            ),
            Ty::Union(n) if n == "Choice" => Type::Choice,
            Ty::Union(n) => Type::Union(UnionId(self.unions.id(n)?)),
            // The built-in `TileProps` is its own type wherever it is
            // written, as `Dir` is (props_at's result, builtin_calls.rs).
            Ty::Record(n) if n == crate::symbols::TILE_PROPS => Type::TileProps,
            Ty::Record(n) => Type::Record(RecordId(self.records.id(n)?)),
            Ty::Kind(n) => Type::Kind(KindId(self.kinds.id(n)?)),
            Ty::Protocol(n) => Type::Protocol(ProtocolId(self.protocols.id(n)?)),
            Ty::Optional(t) => Type::Optional(boxed(t)?),
            Ty::Array(t, Some(n)) => Type::Array(boxed(t)?, *n),
            Ty::Ring(t, n) => Type::Ring(boxed(t)?, *n),
            Ty::Tile(set) => Type::Tile(self.asset(set)?.0),
            Ty::Map(set) => Type::Map(self.asset(set)?.0),
            Ty::Index(arr, i) => Type::Index(self.index_of(arr)?, width(*i)),
            Ty::Row(table, i) => Type::Row(TableId(self.tables.id(table)?), width(*i)),
            Ty::Frame(s) => Type::Frame(self.asset(s)?.0),
            Ty::Anim(s) => Type::Anim(self.asset(s)?.0),
        })
    }

    /// ldh-ir's type `t` as today's: what the side tables hold and what a
    /// message names.
    pub fn old(&self, t: &Type) -> Ty {
        let boxed = |t: &Type| Box::new(self.old(t));
        let owned = |s: &str| s.to_owned();
        match t {
            Type::Unit => Ty::Unit,
            Type::Scalar(s) => scalar_ty(*s),
            Type::V2 => Ty::V2,
            Type::Vel2 => Ty::Vel2,
            Type::Text => Ty::Text,
            Type::Dir => Ty::Enum("Dir".into()),
            Type::Choice => Ty::Union("Choice".into()),
            Type::TileProps => Ty::Record("TileProps".into()),
            Type::Asset(k) => Ty::Asset(old_asset_kind(*k)),
            Type::Enum(id) => Ty::Enum(self.enum_name(*id)),
            Type::Union(id) => Ty::Union(owned(self.unions.name(id.0))),
            Type::Record(id) => Ty::Record(owned(self.records.name(id.0))),
            Type::Kind(id) => Ty::Kind(owned(self.kinds.name(id.0))),
            Type::Protocol(id) => Ty::Protocol(owned(self.protocols.name(id.0))),
            Type::Optional(t) => Ty::Optional(boxed(t)),
            Type::Array(t, n) => Ty::Array(boxed(t), Some(*n)),
            Type::Ring(t, n) => Ty::Ring(boxed(t), *n),
            Type::Pool(k) => Ty::Array(Box::new(Ty::Kind(owned(self.kinds.name(k.0)))), None),
            Type::ProtocolPool(p) => Ty::Array(
                Box::new(Ty::Protocol(owned(self.protocols.name(p.0)))),
                None,
            ),
            Type::Tile(a) => Ty::Tile(owned(self.assets.name(a.0))),
            Type::Map(a) => Ty::Map(owned(self.assets.name(a.0))),
            Type::Index(of, w) => Ty::Index(owned(self.index_owner(*of)), old_width(*w)),
            Type::Row(t, w) => Ty::Row(owned(self.tables.name(t.0)), old_width(*w)),
            Type::Frame(a) => Ty::Frame(owned(self.assets.name(a.0))),
            Type::Anim(a) => Ty::Anim(owned(self.assets.name(a.0))),
            // Poison: a type that failed reads as Unknown in the side
            // tables, so no CST pass reports through it (Revision 65).
            Type::Error => Ty::Unknown,
        }
    }

    /// `t` as a message writes it (`u16`, `Walker?`, `foes.Index`).
    pub fn name(&self, t: &Type) -> String {
        // Today's checker has no protocol's pool (it types a pool parameter
        // Unknown), so the elaborator words it as it is written.
        if let Type::ProtocolPool(p) = t {
            return format!("pool {}", self.protocols.name(p.0));
        }
        self.old(t).to_string()
    }
}

pub(crate) fn int_scalar(i: IntTy) -> Scalar {
    match (i.signed, i.bits) {
        (false, 8) => Scalar::U8,
        (true, 8) => Scalar::I8,
        (false, 16) => Scalar::U16,
        (true, 16) => Scalar::I16,
        (false, _) => Scalar::U32,
        (true, _) => Scalar::I32,
    }
}

/// Integer scalar `s` as today's `IntTy`, whose helpers word the remedies.
pub(crate) fn int_ty(s: Scalar) -> IntTy {
    IntTy::new(s.signed(), s.bits() as u8)
}

fn scalar_ty(s: Scalar) -> Ty {
    match s {
        Scalar::Fx => Ty::Fx,
        Scalar::Px => Ty::Px,
        Scalar::Bool => Ty::Bool,
        s => Ty::Int(int_ty(s)),
    }
}

fn width(i: IntTy) -> IndexWidth {
    if i.bits > 8 {
        IndexWidth::U16
    } else {
        IndexWidth::U8
    }
}

fn old_width(w: IndexWidth) -> IntTy {
    match w {
        IndexWidth::U8 => IntTy::U8,
        IndexWidth::U16 => IntTy::U16,
    }
}

fn asset_kind(k: ty::AssetKind) -> AssetKind {
    match k {
        ty::AssetKind::Sprite => AssetKind::Sprite,
        ty::AssetKind::Tiles => AssetKind::Tiles,
        ty::AssetKind::Palette => AssetKind::Palette,
        ty::AssetKind::Sfx => AssetKind::Sfx,
        ty::AssetKind::Song => AssetKind::Song,
        ty::AssetKind::Map => AssetKind::Map,
        ty::AssetKind::Picture => AssetKind::Picture,
        ty::AssetKind::Font => AssetKind::Font,
        ty::AssetKind::Canvas => AssetKind::Canvas,
    }
}

fn old_asset_kind(k: AssetKind) -> ty::AssetKind {
    match k {
        AssetKind::Sprite => ty::AssetKind::Sprite,
        AssetKind::Tiles => ty::AssetKind::Tiles,
        AssetKind::Palette => ty::AssetKind::Palette,
        AssetKind::Sfx => ty::AssetKind::Sfx,
        AssetKind::Song => ty::AssetKind::Song,
        AssetKind::Map => ty::AssetKind::Map,
        AssetKind::Picture => ty::AssetKind::Picture,
        AssetKind::Font => ty::AssetKind::Font,
        AssetKind::Canvas => ty::AssetKind::Canvas,
        // No `Ty::Asset` names a shade item: it declares no name, so no
        // handle type reaches here.
        AssetKind::Shade => unreachable!("a shade item is no value's type"),
    }
}
