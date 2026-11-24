//! Calls, spawns and waits (design part 12 ▸ The typed AST 5): a call's
//! callee and its positional, complete arguments, the built-ins, a
//! spawn's written arguments and what an `await` waits on.

use super::expr::Expr;
use super::place::Place;
use super::ty::{
    AssetId, CallableId, FieldIx, KindId, ParamIx, PoolId, ProtocolId, RecordId, RngId, UnionId,
    VariantIx,
};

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
    /// By value; a left-out argument is an [`ExprKind::Default`](super::ExprKind::Default).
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
    /// `rand(a, b)` from the scene's default stream (None), or
    /// `bag.rand(a, b)` from the named stream `bag` (04 ▸ 6, `rand`
    /// streams).
    Rand(Option<RngId>),
    /// `bag.reseed(n)`: sets the named stream `bag`'s state to `n`, a
    /// `u16`, its one argument; a statement with no result (04 ▸ 6, `rand`
    /// streams, Revision 1554).
    Reseed(RngId),
    Len,
    Any,
    All,
    /// `pool.count`, the pool's live members, its one argument the pool
    /// (03 ▸ Pool parameters).
    Count,
    /// `pool.first`, the live member in the pool's lowest slot or `none`,
    /// of the pool's element made optional; its one argument the pool (03
    /// ▸ Optional references, rulings ▸ Seventy-ninth round 2).
    First,
    Center,
    Shown,
    Played,
    TileAt,
    PropsAt,
    Settile,
    /// `clear_edits(m)`: empties an `edits` map's log, putting its logged
    /// cells back (question 730 (b)).
    ClearEdits,
    /// `repaint(m, x, y)`: puts the map's own current tile for cell (x, y)
    /// back on the background, as `settile(m, x, y, tile_at(m, x, y))`
    /// does, with no tile type to name.
    Repaint,
    Blit,
    /// `clear(fixed)` or `clear(bg)`: the layer is the built-in's operand,
    /// a word and no value, so the call has no arguments and no result.
    Clear(super::stmt::Layer),
    Save,
    Restore,
    HasSave,
    Rotated,
    AngleOf,
    ScrollXAt,
    ScrollYAt,
    ShowAt,
    /// A canvas's built-in or read-only field (03 ▸ A canvas; 04 §7 ▸
    /// Canvases): the canvas is `args[0]`, by value, then the built-in's
    /// own arguments in parameter order; a field takes none of its own.
    Canvas(CanvasOp),
}

/// What a canvas built-in does (03 ▸ A canvas, Revision 1542): five draw,
/// a proc-level write of the canvas with no result; `ink_at` and `extent`
/// read; `width`, `height` and `pending` are the read-only fields, read
/// through a handle (a named canvas's sides are constants instead).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CanvasOp {
    /// `plot(c, x, y, ink)`.
    Plot,
    /// `hline(c, x0, x1, y, ink)`.
    Hline,
    /// `vline(c, x, y0, y1, ink)`.
    Vline,
    /// `stamp(c, s, frame, x, y)`.
    Stamp,
    /// `fill(c, ink)`.
    Fill,
    /// `ink_at(c, x, y) -> u8`.
    InkAt,
    /// `extent(c, x, y, step) -> u8`.
    Extent,
    /// `c.width`, a `u8`.
    Width,
    /// `c.height`, a `u8`.
    Height,
    /// `c.pending`, a `bool`.
    Pending,
}

impl CanvasOp {
    /// Whether the call changes the canvas's pixels.
    pub fn draws(self) -> bool {
        matches!(
            self,
            CanvasOp::Plot | CanvasOp::Hline | CanvasOp::Vline | CanvasOp::Stamp | CanvasOp::Fill
        )
    }

    /// The built-in's or field's name as source spells it.
    pub const fn word(self) -> &'static str {
        match self {
            CanvasOp::Plot => "plot",
            CanvasOp::Hline => "hline",
            CanvasOp::Vline => "vline",
            CanvasOp::Stamp => "stamp",
            CanvasOp::Fill => "fill",
            CanvasOp::InkAt => "ink_at",
            CanvasOp::Extent => "extent",
            CanvasOp::Width => "width",
            CanvasOp::Height => "height",
            CanvasOp::Pending => "pending",
        }
    }
}

/// Whose default an [`ExprKind::Default`](super::ExprKind::Default) is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DefaultOf {
    Param(CallableId, ParamIx),
    Field(RecordId, FieldIx),
    Payload(UnionId, VariantIx, FieldIx),
}

/// A spawn (04:36): what it makes, where, and the written arguments in
/// written order, each naming its field. No field is filled in: the
/// executor evaluates every field's default first, in declaration order,
/// then these.
#[derive(Clone, Debug, PartialEq)]
pub struct Spawn {
    pub kind: Spawned,
    pub into: SpawnTarget,
    pub args: Vec<SpawnArg>,
}

/// What a spawn makes. A protocol is spawned only into a pool parameter of
/// that protocol (03 ▸ Pool parameters: `spawn P(…) in into`, `Actor`
/// among them), and the actor made is of the passed pool's kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spawned {
    Kind(KindId),
    Protocol(ProtocolId),
}

/// Where a spawn reserves its slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpawnTarget {
    /// No `in`: the kind's own slot, a kind declared in no pool.
    Single,
    /// A declared pool, `in shots`.
    Pool(PoolId),
    /// A pool parameter of the enclosing callable, `in into`: the pool the
    /// caller passed (03 ▸ Pool parameters).
    Param(ParamIx),
}

/// A written spawn argument. `field` is the spawned kind's field, or, for
/// a protocol, the protocol's (its own fields, then the root `Actor`
/// fields), whichever the passed pool's kind declares it as.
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
