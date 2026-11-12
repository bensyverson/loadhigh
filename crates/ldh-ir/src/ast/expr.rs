//! Expressions (design part 12 ▸ The core language,
//! Expressions; ▸ The typed AST 2 to 5).
//!
//! Children are owned (`Box`, `Vec`), not arena ids: the tree is built once
//! by the elaborator and walked top-down by both executors, and nothing
//! points sideways into it; an origin, not a node id, is what links a node
//! to the CST's side tables.

use ldh_tables::{BinOp, SatOp, Scalar, Value};

use super::origin::Origin;
use super::place::Place;
use super::ty::{
    AssetId, CallableId, FieldIx, GlobalId, KindId, LocalSlot, MemberIx, ParamIx, PoolId, RecordId,
    RowIx, SceneId, TableId, Type, UnionId, VariantIx,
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
    /// A number or `bool`, already given its type, rounded and fitted
    /// (guarantee 2): the value's scalar is the type's, or an `Index`'s
    /// integer for an index made from a literal.
    Const(Value),
    /// A string literal, or a character literal's text.
    Text(String),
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
    /// references), a `bool`.
    Alive(Box<Expr>),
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
    Text(String),
    /// `{e}` or `{e:fmt}`.
    Hole {
        value: Expr,
        format: Option<String>,
    },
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
    Global(GlobalId),
    Table(TableId),
    Asset(AssetId),
    Pool(PoolId),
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
    /// An enum's, row's or index's tag as its integer.
    TagInt,
    /// An integer into a typed index, checked against the array's length.
    IntIndex,
    /// An integer into a row, checked against the row count.
    IntRow,
    /// An integer into an enum, checked against the member count.
    IntEnum,
}

/// Whether a cast is checked by the interpreter (`as`) or not (`as!`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Check {
    Checked,
    Unchecked,
}

/// A call, positional and complete (guarantee 5).
#[derive(Clone, Debug, PartialEq)]
pub struct Call {
    pub callee: Callee,
    /// One per parameter, in parameter order.
    pub args: Vec<Arg>,
}

/// What is called, told apart by its node.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Callee {
    Fn(CallableId),
    Proc(CallableId),
    /// A task, only under `await`.
    Task(CallableId),
    Builtin(Builtin),
    /// A `ring<T, N>` method. The receiver is `args[0]`, an [`Arg::Inout`]
    /// place for all five (a ring is a place, and `size` and `top` read it
    /// without a copy), then the method's own arguments: `push` takes one
    /// value. A call stays positional and complete with no receiver slot
    /// on [`Call`], and no other callee needs one.
    Ring(RingOp),
}

/// A `ring<T, N>` method (03 ▸ Types). `pop` and `push` and `clear` mutate
/// the ring; `top` and `size` only read. A `pop` as the whole of a right
/// side (`q.pop() ?? d` too) runs first, as a `proc` call does
/// (`Sugar::EffectfulRight`; rulings ▸ Fifty-sixth round 1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RingOp {
    /// `push(v)`, no value.
    Push,
    /// `pop() -> T?`.
    Pop,
    /// `top() -> T?`.
    Top,
    /// `size`, the count.
    Size,
    /// `clear()`, no value.
    Clear,
}

impl RingOp {
    /// Whether the call changes the ring.
    pub fn mutates(self) -> bool {
        matches!(self, RingOp::Push | RingOp::Pop | RingOp::Clear)
    }
}

/// An argument.
#[derive(Clone, Debug, PartialEq)]
pub enum Arg {
    /// By value; a left-out argument is an [`ExprKind::Default`].
    Value(Expr),
    /// `&p`, of exactly the parameter's type.
    Inout(Place),
}

/// A built-in callable. `clamp` is gone (it desugars), and `say`, `fade`,
/// `menu` and `dialog` are waits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Builtin {
    Abs,
    Sign,
    Min,
    Max,
    Floor,
    Ceil,
    Round,
    Sin,
    Cos,
    Aim,
    Rand,
    Len,
    Any,
    All,
    Center,
    Shown,
    Played,
    TileAt,
    PropsAt,
    Settile,
    Blit,
    Clear,
    Save,
    Restore,
    HasSave,
    Rotated,
    AngleOf,
    ScrollXAt,
    ScrollYAt,
}

/// Whose default an [`ExprKind::Default`] is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DefaultOf {
    Param(CallableId, ParamIx),
    Field(RecordId, FieldIx),
    Payload(UnionId, VariantIx, FieldIx),
}

/// A spawn (04:36): the kind, its pool, and the written arguments in
/// written order, each naming its field. No field is filled in: the
/// executor evaluates every field's default first, in declaration order,
/// then these.
#[derive(Clone, Debug, PartialEq)]
pub struct Spawn {
    pub kind: KindId,
    pub pool: Option<PoolId>,
    pub args: Vec<SpawnArg>,
}

/// A written spawn argument.
#[derive(Clone, Debug, PartialEq)]
pub struct SpawnArg {
    pub field: FieldIx,
    pub value: Expr,
}

/// What an `await` waits on (02 `wait_expr`).
#[derive(Clone, Debug, PartialEq)]
pub enum Wait {
    /// A task call.
    Task(Call),
    Say {
        text: Expr,
        speed: Option<Speed>,
    },
    Fade {
        direction: FadeDirection,
        frames: Expr,
    },
    Menu(Menu),
    Dialog {
        text: Expr,
        choice: Option<Expr>,
    },
}

/// `speed max` or `speed n`.
#[derive(Clone, Debug, PartialEq)]
pub enum Speed {
    Max,
    Frames(Expr),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FadeDirection {
    In,
    Out,
}

/// `menu [ … ]` or `menu targets e`, with its options.
#[derive(Clone, Debug, PartialEq)]
pub struct Menu {
    pub source: MenuSource,
    pub options: Vec<MenuOption>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum MenuSource {
    Items(Vec<Expr>),
    Targets(Expr),
}

#[derive(Clone, Debug, PartialEq)]
pub enum MenuOption {
    At {
        x: Expr,
        y: Expr,
    },
    Wrap,
    Axis(Axis),
    Disabled(Vec<Expr>),
    /// `cursor NAME`: the sprite shown as the cursor.
    Cursor(AssetId),
    Start(Expr),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    Horizontal,
    Vertical,
}
