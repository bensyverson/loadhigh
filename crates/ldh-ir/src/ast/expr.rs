//! Expressions (design part 12 ▸ The core language,
//! Expressions; ▸ The typed AST 2 to 5).
//!
//! Children are owned (`Box`, `Vec`), not arena ids: the tree is built once
//! by the elaborator and walked top-down by both executors, and nothing
//! points sideways into it; an origin, not a node id, is what links a node
//! to the CST's side tables.

use ldh_tables::{BinOp, SatOp, Scalar, Value};

use super::call::{Call, DefaultOf, Spawn, Wait};
use super::glyphs::Glyphs;
use super::origin::Origin;
use super::ty::{
    AnimIx, AssetId, FieldIx, GlobalId, KindId, LocalSlot, MemberIx, ParamIx, PoolId, ProtocolId,
    RecordId, RegisterIx, RowIx, SceneId, TableId, Type, VariantIx,
};
use crate::input::Button;

/// An expression: its concrete type, its origin and what it is.
#[derive(Clone, Debug, PartialEq)]
pub struct Expr {
    pub ty: Type,
    pub origin: Origin,
    pub kind: ExprKind,
}

/// What an expression is.
#[derive(Clone, Debug, PartialEq)]
pub enum ExprKind {
    /// An expression whose typing failed (part 12 ▸ The typed AST,
    /// Revision 65): only in a refused program's tree. Its type is
    /// [`Type::Error`], or the type its form gives whatever failed inside
    /// it (a cast's target).
    Error,
    /// A number or `bool`, already given its type, rounded and fitted
    /// (guarantee 2): the value's scalar is the type's, or an `Index`'s
    /// integer for an index made from a literal.
    Const(Value),
    /// A string literal, or a character literal's text, as its glyphs.
    Text(Glyphs),
    /// A template string, its holes evaluated when shown (03:57).
    Template(Vec<TemplatePart>),
    /// `none`, of an optional type.
    None,
    /// A resolved name (guarantee 3).
    Name(Name),
    /// A member of an enum, or of `Dir`: `.up`, `Dir.up`.
    Member(MemberIx),
    /// A row of a table by name, `foe_kinds.SLIME`.
    Row(TableId, RowIx),
    /// A frame of a sprite, `hero.idle`, by its index in the sprite's
    /// members (`AssetDecl::members`): of type `Frame(sprite)`.
    Frame {
        sprite: AssetId,
        frame: u16,
    },
    /// A sprite's frames, `hero.frames`, an array of its frames in
    /// declaration order (03 ▸ Tile kinds and frames are values).
    Frames(AssetId),
    /// An animation of a sprite, `hero.walk`: of type `Anim(sprite)`.
    Anim {
        sprite: AssetId,
        anim: AnimIx,
    },
    /// A tile kind of a tileset, `level_tiles.wall`, by its index in the
    /// tileset's members: of type `Tile(set)`.
    TileKind {
        set: AssetId,
        kind: u16,
    },
    /// `e.f`: a field of a record, `v2`, `vel2`, `TileProps`, a row's
    /// record, or of the actor a reference names. The receiver's type
    /// says which declaration `field` indexes.
    Field {
        base: Box<Expr>,
        field: FieldIx,
    },
    /// `e?.f`, an optional value.
    OptField {
        base: Box<Expr>,
        field: FieldIx,
    },
    /// `r.alive`: whether the actor reference `r` names (an actor kind or
    /// protocol, or `K` for a single kind's slot) is live (03 ▸ Optional
    /// references), a `bool`. `r` may be an optional reference (`b.alive`
    /// with `b: Ball?` is a test, no access): none is not live.
    Alive(Box<Expr>),
    /// `r?.alive`, `r` an optional reference: a `bool?`, none where `r`
    /// is (03 ▸ Optional references, Revision 83), as `OptField` is to
    /// `Field`.
    OptAlive(Box<Expr>),
    /// `e[i]`, the index already an integer, an `Index` or a `Row`.
    Index {
        base: Box<Expr>,
        index: Box<Expr>,
    },
    /// `a ?? d`.
    Coalesce {
        value: Box<Expr>,
        default: Box<Expr>,
    },
    /// `held.a`, `pressed.start`, `released.b`.
    Button {
        set: ButtonSet,
        button: Button,
    },
    /// `Level.map`, a named scene's map.
    SceneMap(SceneId),
    Unary {
        op: UnaryOp,
        operand: Box<Expr>,
    },
    /// A binary operator with the operands' one type or its vector row
    /// (guarantee 4; 06's `Bin(op, ty)` one layer up).
    Binary {
        op: BinaryOp,
        operands: Operands,
        lhs: Box<Expr>,
        rhs: Box<Expr>,
    },
    /// A conversion, written (`as`, `as!`) or inserted by `fit` or
    /// `operands` (guarantee 2). The target is the node's type.
    Convert {
        conversion: Conversion,
        value: Box<Expr>,
    },
    If {
        cond: Box<Expr>,
        then: Box<Expr>,
        otherwise: Box<Expr>,
    },
    Call(Call),
    /// `b?.hist.pop()`: a ring call whose place's `ActorField` actor is the
    /// chain's optional reference, run only when it is live; its value
    /// optional, none otherwise (rulings ▸ Sixty-first round 4).
    ChainCall(Call),
    /// A record construction, every field in declaration order.
    Record {
        record: RecordId,
        fields: Vec<Expr>,
    },
    /// A union variant (of the node's union type, or `Choice`), its whole
    /// payload in field order.
    Variant {
        variant: VariantIx,
        payload: Vec<Expr>,
    },
    /// A `v2` or `vel2` construction, by the node's type.
    Vector {
        x: Box<Expr>,
        y: Box<Expr>,
    },
    /// An array literal; of a `ring<T, N>` type it is `[]`, the empty
    /// ring (`var todo: ring<Seed, 32> = []`).
    Array(Vec<Expr>),
    /// `[for i in from..to: element]`.
    ArrayRule {
        binder: LocalSlot,
        from: Box<Expr>,
        to: Box<Expr>,
        element: Box<Expr>,
    },
    /// `x is .V`.
    Is {
        value: Box<Expr>,
        variant: VariantIx,
    },
    /// A spawn, the whole of a right side (02:27).
    Spawn(Spawn),
    /// `await …`, the whole of a right side.
    Await(Box<Wait>),
    /// The default of a parameter, field or payload field, standing for an
    /// argument left out (guarantee 5). Its origin is hidden.
    Default(DefaultOf),
}

/// One piece of a template string.
#[derive(Clone, Debug, PartialEq)]
pub enum TemplatePart {
    /// A run of text between holes, as its glyphs.
    Text(Glyphs),
    /// `{e}` or `{e:fmt}`.
    Hole { value: Expr, format: Option<String> },
}

/// What a name resolves to (guarantee 3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Name {
    /// A local of the enclosing body, hidden ones included.
    Local(LocalSlot),
    Param(ParamIx),
    /// A field of the enclosing actor or scene, named bare; for an actor,
    /// a root `Actor` field (`pos`) is one of its fields.
    OwnerField(FieldIx),
    /// `self`, the enclosing actor.
    SelfActor,
    /// The one live actor of a single kind, `K` in `K.field` (03:44).
    Single(KindId),
    /// A field of a named scene, `Level.won`, named from outside the
    /// scene's own body (03 ▸ Naming a scene's field), legal only while
    /// that scene is current.
    SceneField(SceneId, FieldIx),
    Global(GlobalId),
    /// An I/O register of `std.hw.gb.reg`, `reg.scx` (rulings ▸
    /// Sixty-ninth round 1): a `u8` at the address ldh-std's table gives,
    /// never a global in RAM.
    Register(RegisterIx),
    Table(TableId),
    Asset(AssetId),
    /// A part of a sprite, `lead.hat` (03 ▸ A sprite's parts), by its index
    /// in the sprite's `AssetDecl::parts`: of its part's enum type, read
    /// anywhere, written where `settile` may be called.
    Part {
        sprite: AssetId,
        part: u16,
    },
    /// A parted sprite's read-only `pending`, a `bool`: true until the
    /// tiles of its parts' last change have landed (04 §7 ▸ Sprite parts).
    Pending(AssetId),
    Pool(PoolId),
    /// The live actors conforming to a protocol, `G` in `any(G, …)` or
    /// `all(G, …)` (03 ▸ Protocols), of type `ProtocolPool(G)`: the one
    /// place a protocol's name is read as a value.
    Protocol(ProtocolId),
    Builtin(BuiltinValue),
}

/// A value the language supplies under a bare name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuiltinValue {
    Ticks,
    Loading,
    Camera,
    /// `map`, the current scene's map.
    Map,
    /// The ROM's tear and lag counters, which tests read.
    Tear,
    Lag,
    /// `it` in `any(pool, …)`'s or `all(pool, …)`'s predicate (03:48).
    It,
    /// `line`, a raster band's scanline (04:198).
    Line,
    /// `oam.max_per_line`, which tests read (07 ▸ Tests).
    OamMaxPerLine,
    /// `bg.pal`, the background's palette, a palette place (04 §7 ▸ The
    /// background's palette).
    BgPal,
}

/// `held`, `pressed` or `released`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonSet {
    Held,
    Pressed,
    Released,
}

/// A unary operator; its operand's type is the node's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnaryOp {
    /// `-x`.
    Neg,
    /// `~x`.
    BitNot,
    /// `!c`.
    Not,
}

/// A binary operator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinaryOp {
    /// `+ - * / %`, comparisons and `& | ^`.
    Arith(BinOp),
    /// `+% -% *%`.
    Wrap(WrapOp),
    /// `+| -|`.
    Sat(SatOp),
    Shl,
    Shr,
    /// `&&`.
    And,
    /// `||`.
    Or,
}

/// A wrapping operator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WrapOp {
    Add,
    Sub,
    Mul,
}

/// The row of 04 §6 a binary node uses.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Operands {
    /// Both sides are this scalar type (the one-type rule), `bool` for
    /// `&&` and `||`.
    Scalar(Scalar),
    /// Two vectors of this type, under `+`, `-` or a comparison.
    Vector(Vector),
    /// A vector and a scalar, under `*` or `/` (the vector on the left).
    VectorScalar(Vector, Scalar),
    /// A shift: the value's type (the result's) and the count's.
    Shift { value: Scalar, count: Scalar },
    /// A comparison of two different integer types, by exact value (04 §6,
    /// the one-type rule's one exception): `-1 < 200` is true.
    Compare { lhs: Scalar, rhs: Scalar },
    /// `==` or `!=` on two values of this non-numeric type: an enum's
    /// tags, rows, records, asset handles, actor references, or an optional
    /// value against a chain.
    Equality(Type),
}

/// `v2` or `vel2`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Vector {
    V2,
    Vel2,
}

/// A conversion. The source is the operand's type and the target the
/// node's, so neither is repeated here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Conversion {
    /// An integer into an integer holding all its values, whatever the
    /// signedness (`u8` into `i16`; rulings ▸ Fifty-ninth round 1), or
    /// `fx` into `px`.
    Widen,
    /// An `Index` or `Row` read as its integer.
    IndexInt,
    /// A `vel2` widened into a `v2`.
    Vel2ToV2,
    /// A `Dir` made its unit `v2` (04:80).
    DirUnit,
    /// A value into an optional place (`K` into `K?`).
    Some,
    /// A row standing for its record where the record is expected
    /// (03 ▸ Tables), a copy out of ROM.
    RowRecord,
    /// `as` or `as!`.
    Cast { cast: Cast, check: Check },
}

/// What a written cast converts between.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cast {
    /// A number into a number (04 §6's `as`).
    Number,
    /// `bool as u8` (or another integer).
    BoolInt,
    /// `bool as fx` or `bool as px`: 0 or 1.0.
    BoolFixed,
    /// An enum's, row's, index's or frame's tag as its integer.
    TagInt,
    /// An integer into a typed index, checked against the array's length.
    IntIndex,
    /// An integer into a row, checked against the row count.
    IntRow,
    /// An integer into an enum, checked against the member count.
    IntEnum,
    /// An integer into a sprite's frame, checked against the sprite's frame
    /// count (`k as hero`); the frame into an integer is `TagInt`.
    IntFrame,
}

/// Whether a cast is checked by the interpreter (`as`) or not (`as!`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Check {
    Checked,
    Unchecked,
}
