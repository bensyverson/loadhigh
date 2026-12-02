//! The typed AST (design part 12 ▸ The typed AST): what the elaborator in
//! ldh-check produces for every program that parses, and what the
//! interpreter runs and the lowering reads once the checker accepts it
//! ([`Program::verdict`]); a refused program's tree holds an Error node
//! ([`ExprKind::Error`], [`StmtKind::Error`], [`Type::Error`]) wherever
//! typing failed, and the guarantees below hold for an accepted one. It is not LIR, which the
//! lowering makes from it (06).
//!
//! What the types guarantee, by part 12's numbering:
//!
//! 1. [`Type`] has no Unknown, no literal type and no tuple type, and an
//!    accepted tree no [`Type::Error`].
//! 2. Every conversion is an [`ExprKind::Convert`] node, and a literal is an
//!    [`ExprKind::Const`] holding an `ldh_tables::Value`, already fitted.
//! 3. A name is a [`Name`]: a slot, an index or a declaration id, never a
//!    string.
//! 4. [`ExprKind::Binary`] carries its [`Operands`] row.
//! 5. A [`Call`] names its [`Callee`] by kind and holds one [`Arg`] per
//!    parameter, a left-out one as [`ExprKind::Default`].
//! 6. Every expression, place, pattern, statement, arm, binder, handler and
//!    declaration has an [`Origin`].
//! 7. [`KindDecl`] holds its fields with types (the root `Actor` fields
//!    included), size and conformances; [`PoolDecl`] its capacity;
//!    [`TableDecl`] its cells; [`AssetDecl`] its handle.
//!
//! What they cannot say is listed where it applies (a spawn, `await` or
//! `proc` call only as the whole of a right side; a call's argument count
//! matching its parameters), and is the elaborator's to keep.

mod asset;
mod call;
mod decl;
mod expr;
mod fixed;
mod glyphs;
mod origin;
mod place;
mod print;
mod sent_names;
mod sprite_order;
mod stmt;
mod ty;

pub use asset::{
    AnimTiles, Animation, AssetData, FontWidth, GRAY_NAMES, LegendSpawn, MapCells, MapData,
    MapStorage, PaletteColor, TargetSheet, TileProp, Tone, is_palette_name,
};
pub use call::{
    Arg, Axis, Builtin, Call, Callee, CanvasOp, DefaultOf, FadeDirection, Menu, MenuOption,
    MenuSource, RingOp, Spawn, SpawnArg, SpawnTarget, Spawned, Speed, Wait,
};
pub use decl::{
    AssetDecl, Band, CallableDecl, CallableKind, Conformance, Edge, EnumDecl, EventDecl, FieldDecl,
    FrameShift, Game, GlobalDecl, Handler, HitTarget, Hitbox, KindDecl, KindField, Owner, Param,
    PartDecl, Pass, PoolDecl, Program, ProtocolDecl, RasterDecl, RasterTarget, RecordDecl, RngDecl,
    RootField, SceneDecl, SceneSetting, ShiftDecl, Size, TITLE_MAX, TableDecl, TableRow, TestDecl,
    Trigger, UnionDecl, VariantDecl, Verdict, Voice,
};
pub use expr::{
    BinaryOp, BuiltinValue, ButtonSet, Cast, Check, Conversion, Expr, ExprKind, Name, Operands,
    TemplatePart, UnaryOp, Vector, WrapOp,
};
pub use fixed::{default_text_layer, fixed_layer};
pub use glyphs::{Glyph, Glyphs};
pub use ldh_target::Target;
pub use origin::{CstKey, CstKind, FileId, Hidden, Link, Origin, Span, Sugar};
pub use place::{Place, PlaceBase, PlaceSeg};
pub use print::{Printer, Scope};
pub use sent_names::{
    Clash, ImageDir, SentName, Stems, SymbolOwner, Symbols, declaration_order, named_palettes,
    palette_label, sent_images, sent_names,
};
pub use sprite_order::sprite_order;
pub use stmt::{
    Arm, Binder, Block, Body, Clause, ForSource, Frozen, KillTarget, Layer, Local, Mask, Music,
    Mutability, Pattern, PatternKind, Seamless, Stmt, StmtKind, Suspended, TestStmt, TextStmt,
    WaitFor,
};
pub use ty::{
    AnimIx, AssetId, AssetKind, CallableId, EnumId, EventId, FieldIx, GlobalId, IndexOf,
    IndexWidth, KindId, LocalSlot, MemberIx, ParamIx, PoolId, ProtocolId, RasterId, RecordId,
    RegisterIx, RngId, RowIx, SceneId, TableId, Type, UnionId, VariantIx,
};
