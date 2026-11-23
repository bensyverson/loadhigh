//! The concrete `Type` of the typed AST (design part 12 ▸ The typed AST,
//! guarantee 1), and the ids that name declarations and slots.
//!
//! `Type` has no Unknown, no literal type and no tuple awaiting context:
//! those are states of checking, which ldh-check's working type adds on
//! top of `Type` by composition (part 12 ▸ The pipeline). A nominal type
//! names its declaration by id, an index into [`super::Program`]'s lists,
//! so a resolved name cannot be spelled wrong.

use ldh_tables::Scalar;

macro_rules! ids {
    ($($(#[$meta:meta])* $name:ident;)*) => {
        $(
            $(#[$meta])*
            #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
            pub struct $name(pub u32);

            impl $name {
                /// The position in the list this id indexes.
                pub const fn index(self) -> usize {
                    self.0 as usize
                }
            }
        )*
    };
}

ids! {
    /// An enum in [`super::Program::enums`].
    EnumId;
    /// A union in [`super::Program::unions`].
    UnionId;
    /// A record in [`super::Program::records`].
    RecordId;
    /// A protocol in [`super::Program::protocols`].
    ProtocolId;
    /// An actor kind in [`super::Program::kinds`].
    KindId;
    /// A scene in [`super::Program::scenes`].
    SceneId;
    /// A top-level `let` with a type, or `var`, in [`super::Program::globals`].
    GlobalId;
    /// A table in [`super::Program::tables`].
    TableId;
    /// An asset (sprite, tiles, palette, sfx, song, map, picture, font) in
    /// [`super::Program::assets`].
    AssetId;
    /// A `fn`, `proc` or `task` in [`super::Program::callables`].
    CallableId;
    /// A pool in [`super::Program::pools`].
    PoolId;
    /// An event in [`super::Program::events`].
    EventId;
    /// A raster in [`super::Program::rasters`].
    RasterId;
    /// An `rng` stream in [`super::Program::rngs`].
    RngId;
    /// A field of a record, kind, protocol, scene, union variant or built-in
    /// value type, in its declaration order (a kind's own fields, then the
    /// root `Actor` fields it does not declare).
    FieldIx;
    /// A parameter of the enclosing callable.
    ParamIx;
    /// A local's slot in its body's [`super::Body::locals`], hidden locals
    /// included.
    LocalSlot;
    /// A member of an enum (or of the built-in `Dir`).
    MemberIx;
    /// A variant of a union (or of the built-in `Choice`).
    VariantIx;
    /// A row of a table.
    RowIx;
    /// An animation of a sprite asset.
    AnimIx;
    /// An I/O register of `std.hw.gb.reg`, its index in
    /// `ldh_std::reg::REGISTERS`, which gives its address and access.
    RegisterIx;
}

/// A type every value in the typed AST has (part 12 ▸ The typed AST 1).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Type {
    /// No value: a call of a proc with no return type, as a statement.
    Unit,
    /// `u8`, `i8`, `u16`, `i16`, `u32`, `i32`, `fx`, `px` or `bool`.
    Scalar(Scalar),
    V2,
    Vel2,
    Text,
    /// The built-in direction enum (03 ▸ D-SHADOWS-BUILTIN), its own type
    /// because the vector rows convert it to a unit `v2` (04:80).
    Dir,
    /// The menu's built-in result union, `Pick(index: u8)` or `Back`.
    Choice,
    /// `props_at`'s result: one `bool` per tile property the program names,
    /// in [`super::Program::tile_props`].
    TileProps,
    Asset(AssetKind),
    Enum(EnumId),
    Union(UnionId),
    Record(RecordId),
    /// A reference to a live actor of this kind.
    Kind(KindId),
    /// A reference to an actor conforming to this protocol.
    Protocol(ProtocolId),
    Optional(Box<Type>),
    /// An array and its length, always known in a checked program.
    Array(Box<Type>, u32),
    Ring(Box<Type>, u32),
    /// A pool of this kind (`pool P` as a parameter, or a pool's name): its
    /// live members, iterated by `for` and filled by `spawn … in`.
    Pool(KindId),
    /// A pool parameter typed by a protocol, `into: pool Projectile` (03 ▸
    /// Pool parameters): any of the running scene's pools whose kind
    /// conforms (`pool Actor`, any pool), its members references of the
    /// protocol. A parameter's type only (D-POOL-TYPE-PLACE elsewhere).
    ProtocolPool(ProtocolId),
    /// A tile kind of the named tileset, `level_tiles.Tile`.
    Tile(AssetId),
    /// A handle holding only maps of the named tileset, `level_tiles.Map`
    /// (03 ▸ Asset handles; rulings ▸ Sixty-seventh round 9). A bare `map`
    /// in a program of several tilesets, which may hold a map of any, is
    /// `Asset(AssetKind::Map)`.
    Map(AssetId),
    /// The typed index of a top-level array, `foes.Index` (03 ▸ Arrays),
    /// of a table, `foe_kinds.Index`, or of a pool, `rocks.Index` (03 ▸
    /// Tables, Revision 170; rulings ▸ Eighty-third round 3).
    Index(IndexOf, IndexWidth),
    /// A row of a table, `foe_kinds.Row` (03 ▸ Tables).
    Row(TableId, IndexWidth),
    /// A frame of the sprite.
    Frame(AssetId),
    /// An animation of the sprite.
    Anim(AssetId),
    /// The type of an expression whose typing failed, or a written type
    /// that names nothing (part 12 ▸ The typed AST, Revision 65): only in
    /// a refused program's tree, where it is poison, as Unknown is while
    /// checking.
    Error,
}

/// What a typed index counts the elements of: a top-level array's, a
/// table's rows, or a pool's slots.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum IndexOf {
    Global(GlobalId),
    Table(TableId),
    Pool(PoolId),
}

/// The integer an `Index` or `Row` is: a `u8` up to 256 elements, a `u16`
/// past that. An enum, so no other width can be written.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum IndexWidth {
    U8,
    U16,
}

impl IndexWidth {
    /// The integer type every number rule reads it as.
    pub const fn scalar(self) -> Scalar {
        match self {
            IndexWidth::U8 => Scalar::U8,
            IndexWidth::U16 => Scalar::U16,
        }
    }
}

/// The asset handle types (03 ▸ Asset handles).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AssetKind {
    Sprite,
    Tiles,
    Palette,
    Sfx,
    Song,
    Map,
    Picture,
    Font,
    /// A canvas, `canvas pad 128x96` (03 ▸ A canvas): a handle to a buffer
    /// in RAM, passed and stored as a picture's is.
    Canvas,
    /// A `shade` item (question 993): no handle, no type names it — the
    /// item declares no name — so no checked program's `Type` holds this.
    Shade,
}

impl AssetKind {
    /// The word a type annotation spells it with.
    pub const fn word(self) -> &'static str {
        match self {
            AssetKind::Sprite => "sprite",
            AssetKind::Tiles => "tiles",
            AssetKind::Palette => "palette",
            AssetKind::Sfx => "sfx",
            AssetKind::Song => "song",
            AssetKind::Map => "map",
            AssetKind::Picture => "picture",
            AssetKind::Font => "font",
            AssetKind::Canvas => "canvas",
            AssetKind::Shade => "shade",
        }
    }
}

impl Type {
    pub const U8: Type = Type::Scalar(Scalar::U8);
    pub const I8: Type = Type::Scalar(Scalar::I8);
    pub const U16: Type = Type::Scalar(Scalar::U16);
    pub const I16: Type = Type::Scalar(Scalar::I16);
    pub const U32: Type = Type::Scalar(Scalar::U32);
    pub const I32: Type = Type::Scalar(Scalar::I32);
    pub const FX: Type = Type::Scalar(Scalar::Fx);
    pub const PX: Type = Type::Scalar(Scalar::Px);
    pub const BOOL: Type = Type::Scalar(Scalar::Bool);
}
