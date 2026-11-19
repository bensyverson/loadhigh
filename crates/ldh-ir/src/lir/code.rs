//! LIR's code: blocks of ops ending in one terminator (06 ▸ LIR). Values
//! are typed slots (an owner's field or frame local at an offset from the
//! owner's base, an absolute `var`, a temporary, a constant); LIR has no
//! registers or stack, and the backend picks register use per op from the
//! pattern table.

use serde::{Deserialize, Serialize};

use super::{EventId, KindIx, SceneIx, SiteIx, scalar};
use crate::ast::ButtonSet;
use crate::input::Button;

/// A block's index in its script.
pub type BlockId = usize;

/// Straight-line ops and one terminator. Every wait is a terminator that
/// names its resume block.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Block {
    /// The source line the block starts at, and its file's name: what the
    /// backend names the block's section for (06 ▸ Stages 5).
    pub file: String,
    pub line: u32,
    pub ops: Vec<Op>,
    pub term: Term,
    /// The owner's trail whose record the block's waits store to, when it
    /// is not its script's own: a `race` branch after the first runs on a
    /// record of its own (patterns.md T12, §8).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trail: Option<usize>,
}

/// A typed value slot.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Operand {
    Imm {
        value: i64,
        #[serde(with = "scalar")]
        ty: ldh_tables::Scalar,
    },
    /// At `offset` from the current base (`DE`): the owner's field or frame
    /// local, or in a `for` body the item's field (patterns.md `fld`, `loc`).
    Base {
        offset: u16,
        #[serde(with = "scalar")]
        ty: ldh_tables::Scalar,
    },
    /// The owner's field inside a `for` body, through the saved base
    /// (patterns.md F1).
    Saved {
        offset: u16,
        #[serde(with = "scalar")]
        ty: ldh_tables::Scalar,
    },
    /// An absolute address: a `var`, a scene field, a single actor's field
    /// (patterns.md `var`, K7).
    Abs {
        address: u16,
        #[serde(with = "scalar")]
        ty: ldh_tables::Scalar,
    },
    /// An expression temporary, never live across a wait or a call.
    Tmp {
        index: u8,
        #[serde(with = "scalar")]
        ty: ldh_tables::Scalar,
    },
    /// In an `on hit` handler, the field at `offset` of the other actor,
    /// whose slot phase 4 leaves in `hOther` (patterns.md `ref.f`, A4;
    /// Errata 12).
    Other {
        offset: u16,
        #[serde(with = "scalar")]
        ty: ldh_tables::Scalar,
    },
    /// The field at `offset` from the address held in the two bytes at
    /// `ptr`, a callee's frame slot (patterns.md `rarg`, K2): an `inout`,
    /// actor or record parameter.
    Ind {
        ptr: u16,
        offset: u16,
        #[serde(with = "scalar")]
        ty: ldh_tables::Scalar,
    },
    /// The field at `offset` of a single kind's one slot, in slot group
    /// `group` (patterns.md K7): ldh-lower resolves it to an [`Operand::Abs`]
    /// once the union places the slots, so no program it returns holds one.
    Single {
        group: usize,
        offset: u16,
        #[serde(with = "scalar")]
        ty: ldh_tables::Scalar,
    },
}

impl Operand {
    pub fn ty(&self) -> ldh_tables::Scalar {
        match self {
            Operand::Imm { ty, .. }
            | Operand::Base { ty, .. }
            | Operand::Saved { ty, .. }
            | Operand::Abs { ty, .. }
            | Operand::Tmp { ty, .. }
            | Operand::Other { ty, .. }
            | Operand::Ind { ty, .. }
            | Operand::Single { ty, .. } => *ty,
        }
    }
}

/// An arithmetic or bitwise operator. The wrapping spellings lower to the
/// same op as the plain ones (06 ▸ LIR: the ROM's plain operators wrap).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Arith {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    And,
    Or,
    Xor,
    /// `+|`, `-|`: saturating.
    SatAdd,
    SatSub,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Compare {
    Lt,
    Le,
    Gt,
    Ge,
    Eq,
    Ne,
}

/// One straight-line operation.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Op {
    /// `dst = src`, both of one type.
    Copy { dst: Operand, src: Operand },
    /// `dst = a op b` in the operands' one type (04 §6).
    Bin {
        op: Arith,
        dst: Operand,
        a: Operand,
        b: Operand,
    },
    /// `dst = src` converted between types: a widening, or a cast the ROM
    /// does unchecked (06 ▸ LIR `Cast`; the checks are the interpreter's).
    Cast { dst: Operand, src: Operand },
    /// `dst = cond` as a bool (patterns.md `cmp→bool`).
    Set { dst: Operand, cond: Cond },
    /// Spawn a `kind` actor into a slot group (`group` indexes
    /// [`super::Program::groups`]), then store each argument to
    /// the new slot's field at its offset (K3).
    Spawn {
        kind: KindIx,
        group: usize,
        args: Vec<(u16, Operand)>,
        /// Where a spawn that can fail stores whether it made the actor (1)
        /// or found no slot (0), for its `else` (K3's `HL` = 0).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        ok: Option<Operand>,
    },
    /// K12: `dst` = `lo` + the default stream's next value mod
    /// (`hi` − `lo` + 1), one xorshift16 step (04 §6), `lo` and `hi`
    /// constants of `dst`'s one-byte type.
    Rand { dst: Operand, lo: u8, hi: u8 },
    /// K2: the two bytes at `dst` = the address of `of`'s first byte (a
    /// place, its type ignored), for a callee's `inout`, actor or record
    /// parameter.
    Addr { dst: u16, of: Operand },
    /// K2 for a constant record: the two bytes at `dst` = the address of
    /// these bytes, kept in ROM (never across a 256-byte page).
    AddrData { dst: u16, bytes: Vec<u8> },
    /// K1: call routine `routine` (an index of [`super::Program::routines`]),
    /// its arguments already in its frame; `live_temps` bytes of
    /// temporaries from `Tmp` 0 are kept across it, as [`Op::Emit`] keeps
    /// them.
    Call { routine: usize, live_temps: u8 },
    /// `dst <<= n` (`left`) or `dst >>= n`, in place, a bit at a time (04
    /// §6: arithmetic on a signed type, logical on an unsigned one; `n`
    /// at most the width, past which the result no longer changes;
    /// patterns.md Errata 18, S7's X13).
    Shift { dst: Operand, left: bool, n: u8 },
    /// K11: request sound effect `id` (its index among the program's
    /// `sfx`, from 1) for this tick.
    Play(u8),
    /// `r.push(v)` (patterns.md Errata 37): the item in the ring's buffer
    /// goes on top; a full ring first drops its oldest item.
    RingPush { ring: Ring },
    /// `r.pop()`: `ok` = 1 and the top item taken off into the ring's
    /// buffer, or `ok` = 0 when the ring is empty (its `none`).
    RingPop { ring: Ring, ok: Operand },
    /// `props_at(map, cx, cy)` (05 ▸ std.platformer ▸ The one map read;
    /// patterns.md Errata 19): `dst`, a `u8`, = the flag byte of the cell's
    /// tile kind, bit `i` the program's tile property `i`; a column off the
    /// map is the map's [`super::Map::off_column`], a row off it (its
    /// column in range) 0. `map` is a map handle (a `u8`), `cx` and `cy`
    /// `i16`s.
    PropsAt {
        dst: Operand,
        map: Operand,
        cx: Operand,
        cy: Operand,
    },
    /// `tile_at(map, cx, cy)`: `dst`, a `u8`, = the cell's tile kind; a
    /// cell off the map is a precondition the ROM does not check (05).
    TileAt {
        dst: Operand,
        map: Operand,
        cx: Operand,
        cy: Operand,
    },
    /// `settile(map, cx, cy, tile)` (K10; patterns.md Errata 23): the
    /// `ram` map's shadow cell = `tile` (a `u8` kind), or the cell logged
    /// in an `edits` map's log (Errata 980), and one byte, the
    /// kind's tile, queued on the visible lane at the cell's place in the
    /// scene's picture, its tick's group opted in to tearing when
    /// `allow_tear`. `map` is a handle, `cx` and `cy` `i16`s in range
    /// (the interpreter's bounds check); a cell past the hardware map's
    /// columns or rows stops the ROM, as the interpreter stops it.
    SetTile {
        map: Operand,
        cx: Operand,
        cy: Operand,
        tile: Operand,
        #[serde(default, skip_serializing_if = "is_false")]
        allow_tear: bool,
    },
    /// `clear_edits(map)` (05 ▸ std.platformer's map read, Revision 570):
    /// the `edits` map's log emptied, and where the scene shows the map,
    /// each cell it held queued back to its data's tile, in the order the
    /// cells were first logged. `map` is a handle. `allow_tear`: the
    /// scene's `allow tear` opts the tick's group in to tearing, as a
    /// `SetTile`'s does (review rv147 F3).
    ClearEdits {
        map: Operand,
        #[serde(default, skip_serializing_if = "is_false")]
        allow_tear: bool,
    },
    /// `dst = array[index]` (patterns.md Errata 46): element `index`, a
    /// one-byte value, of an array of `dst`'s type, its elements `dst`'s
    /// width apart. `dst` is a `Tmp` or an `Abs`. The ROM does not check
    /// the index, which the interpreter does.
    LoadAt {
        dst: Operand,
        array: ArrayAt,
        index: Operand,
    },
    /// `array[index] = src`, the array in WRAM at `array`, its elements
    /// `src`'s width apart; `src` is a `Tmp`, an `Abs` or a constant.
    StoreAt {
        array: u16,
        index: Operand,
        src: Operand,
    },
    /// Mark the current slot kill-pending (K4).
    Kill,
    /// Hold `camera` to the showing scene's bounds after a write to it
    /// (04 §7 ▸ Camera): each axis between 0 and [`super::Program::camera`]'s
    /// bound for the scene's map, which its start stores.
    CameraClamp,
    /// `wEmitPos` = the place of the turn running this block (06 ▸ Resume).
    EmitPlace(u8),
    /// Call the event's dispatch: the scene's own, directly, from a scene's
    /// code; the event's vector from a kind's code (K8; Errata 8).
    /// `live_temps` is how many bytes of temporaries, from `Tmp` 0, hold
    /// `let`s live across the call: the entered handlers use the same
    /// temporaries, so the backend keeps those bytes around it (patterns.md
    /// §1: no temporary is live across a call, so the caller saves them).
    Emit {
        event: EventId,
        via: EmitVia,
        #[serde(default, skip_serializing_if = "is_zero")]
        live_temps: u8,
    },
    /// T16: OR in the site's bit; a pooled `others` site stores its slot
    /// in `wSuspOwner` first.
    SuspendSet(SiteIx),
    /// T16 at the body's end: clear the site's bit alone.
    SuspendClear(SiteIx),
    /// T12: each later branch's record (an index in the owner's trails)
    /// set to resume at its first block; the first branch falls in on the
    /// parent trail.
    Fork { branches: Vec<(usize, BlockId)> },
    /// T13: each record named nulled, a T record's timer zeroed too: the
    /// losers of a `race` its winner ends.
    Abort { trails: Vec<usize> },
    /// F1's saved base restored, for a terminator that leaves a `for`
    /// body other than by [`Term::ForNext`]: a `goto`, which ends the
    /// script from inside the loop.
    LeaveFor,
    /// K9 (patterns.md Errata 13): a fixed-font text's glyphs, piece by
    /// piece, queued as one write from `address` in video memory on the
    /// write queue's visible lane (04 §7), its tick's group opted in to
    /// tearing when `allow_tear`.
    Text {
        address: u16,
        pieces: Vec<TextPiece>,
        #[serde(default, skip_serializing_if = "is_false")]
        allow_tear: bool,
    },
}

fn is_false(b: &bool) -> bool {
    !*b
}

/// Where an array a computed index reads is (patterns.md Errata 46).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArrayAt {
    /// A `var`'s, at this WRAM address.
    Ram(u16),
    /// A constant's, an index of [`super::Program::tables`].
    Rom(usize),
}

/// Where a `ring<T, N>` is (patterns.md Errata 37): two header bytes, the
/// index of its oldest item then its count, which a scene's start clears
/// with its record; its `capacity` items of `size` bytes from `items`,
/// on one page; and the buffer an item moves through, `size` bytes at
/// `buf`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ring {
    pub head: u16,
    pub items: u16,
    pub capacity: u8,
    pub size: u8,
    pub buf: u16,
}

/// One piece of a [`Op::Text`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextPiece {
    /// A literal's glyphs: an index of [`super::Program::texts`].
    Lit(usize),
    /// A `u8` hole, in decimal with no padding (03 ▸ Templates).
    U8(Operand),
    /// A `u16` hole in decimal, right-aligned in `width` cells by spaces
    /// (a `{v:N}` format; 0 for none), a wider number keeping every digit
    /// (03 ▸ Templates ▸ Formats; patterns.md Errata 41).
    U16 { value: Operand, width: u8 },
}

fn is_zero(n: &u8) -> bool {
    *n == 0
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EmitVia {
    Direct(SceneIx),
    Vector,
}

/// A branch condition: flags a terminator consumes directly.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Cond {
    /// A stored bool (or any integer) is non-zero (T3).
    Truthy(Operand),
    Compare {
        op: Compare,
        a: Operand,
        b: Operand,
    },
    /// `held.x`, `pressed.x`, `released.x` (K14).
    Button {
        #[serde(with = "button_set")]
        set: ButtonSet,
        button: Button,
    },
    Not(Box<Cond>),
}

/// What the end of a trail's script stores (T10, T11).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EndAction {
    /// A D handler: `ret`.
    Ret,
    /// The record's resume goes null.
    Null,
    /// The record goes back to its idle block.
    Idle(BlockId),
    /// `every N` re-arms its timer at N, resuming at its entry.
    Rearm(u16),
}

/// A block's terminator.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Term {
    Goto(BlockId),
    If {
        cond: Cond,
        then: BlockId,
        otherwise: BlockId,
    },
    /// `wait N` on a T record (T6).
    WaitTicks {
        n: u16,
        resume: BlockId,
    },
    /// `wait until c`: the resume is `cond`'s pure block, entered at once
    /// (T8); that block ends in an `If` to `resume` or [`Term::Return`].
    WaitUntil {
        cond: BlockId,
        resume: BlockId,
    },
    /// `wait press b`, `wait release b` (T9): the resume is the edge block
    /// `edge`, which tests the button and falls into `resume`.
    WaitEdge {
        edge: BlockId,
        resume: BlockId,
    },
    /// T7.
    Yield {
        resume: BlockId,
    },
    /// `ret` from the block, the trail left as it is: a false `when`
    /// guard, an untrue `wait until` or an untaken edge.
    Return,
    /// The script ends (T10, T11).
    End(EndAction),
    /// A `race` branch after the first has won (T13, patterns.md Errata
    /// 35): the parent trail `trail`'s record resumes at `join` (a T
    /// record's timer zeroed), `hRejoin` is set and the turn ends, so the
    /// walk goes back to that trail's turn ([`super::Trail::rejoin`]) and
    /// the join runs there, as the interpreter runs every branch and the
    /// join in the parent's turn.
    Rejoin {
        trail: usize,
        join: BlockId,
    },
    /// T15: `wNextScene` = the scene, then the issuing trail ends.
    GotoScene {
        scene: SceneIx,
        end: EndAction,
    },
    /// F1's FOR_INIT: save the base, then visit each slot of the slot
    /// group `group` that passes the slot test, with the item as the
    /// base, running `body` (which ends in [`Term::ForNext`]); then `done`.
    ForPool {
        group: usize,
        body: BlockId,
        done: BlockId,
    },
    /// F1's FOR_STEP: the next slot of the loop `ForPool` began.
    ForNext {
        group: usize,
        body: BlockId,
        done: BlockId,
    },
}

mod button_set {
    use serde::{Deserialize, Deserializer, Serializer};

    use crate::ast::ButtonSet;

    pub fn serialize<S: Serializer>(set: &ButtonSet, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(match set {
            ButtonSet::Held => "held",
            ButtonSet::Pressed => "pressed",
            ButtonSet::Released => "released",
        })
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<ButtonSet, D::Error> {
        match String::deserialize(d)?.as_str() {
            "held" => Ok(ButtonSet::Held),
            "pressed" => Ok(ButtonSet::Pressed),
            "released" => Ok(ButtonSet::Released),
            other => Err(serde::de::Error::custom(format!(
                "`{other}` is not held, pressed or released"
            ))),
        }
    }
}
