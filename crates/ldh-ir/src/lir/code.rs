//! LIR's code: blocks of ops ending in one terminator (06 ▸ LIR). Values
//! are typed slots (an owner's field or frame local at an offset from the
//! owner's base, an absolute `var`, a temporary, a constant); LIR has no
//! registers or stack, and the backend picks register use per op from the
//! pattern table.

use serde::{Deserialize, Serialize};

use super::{EventId, KindIx, SceneIx, SiteIx, Term, scalar};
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
        /// Where a spawn as a value stores the new slot's address, or 0
        /// when it found no slot: a `u16` temporary (K3's `HL`).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        at: Option<Operand>,
        /// Some when the kind's spawn runs code, its computed field
        /// defaults ([`super::Program::field_defaults`]): the bytes of
        /// temporaries the spawner keeps across it, as an [`Op::Call`]'s
        /// `live_temps`; the passes treat such a spawn as a call.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        live_temps: Option<u8>,
    },
    /// Before a spawn into a `recycle` pool's group (one with a
    /// [`super::SlotGroup::order`]) and its arguments: when every slot is
    /// taken, the oldest member in the spawn order is freed at once, its
    /// generation bumped, the suspensions it issued ended and its index
    /// dropped from the order, so the spawn that follows takes its slot
    /// (04 ▸ 3 ▸ Recycling pools).
    Recycle { group: usize },
    /// `dst`, a `u16`, = the address of slot `index` (a one-byte value)
    /// of slot group `group` when its member is live (spawned before this
    /// tick and not killed this tick, as F1's walk tests it), else 0: a
    /// pool's subscript as a reference (03 ▸ Pool parameters; patterns.md
    /// Errata 250). An index past the group's slots reads 0 (the
    /// interpreter's bounds check stops there).
    SlotOf {
        dst: Operand,
        group: usize,
        index: Operand,
    },
    /// K12: `dst` = `lo` + the default stream's next value mod
    /// (`hi` − `lo` + 1), one xorshift16 step (04 §6), `lo` and `hi`
    /// constants of `dst`'s one-byte type; `stream`, a named stream's
    /// word (`rng NAME`), in place of the default's.
    Rand {
        dst: Operand,
        lo: u8,
        hi: u8,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        stream: Option<u16>,
    },
    /// K12 with bounds read at run time: [`Op::Rand`] with `lo` and `hi`
    /// one-byte operands of `dst`'s type, the count `hi` − `lo` + 1 taken
    /// as the interpreter takes it (ldh-tables rand.rs ▸ RandStream::rand):
    /// a reversed pair compares in the bounds' signedness and takes the
    /// 16-bit modulus.
    RandSpan {
        dst: Operand,
        lo: Operand,
        hi: Operand,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        stream: Option<u16>,
    },
    /// K2: the two bytes at `dst` = the address of `of`'s first byte (a
    /// place, its type ignored), for a callee's `inout`, actor or record
    /// parameter.
    Addr { dst: u16, of: Operand },
    /// K2 for a constant record: the two bytes at `dst` = the address of
    /// these bytes, kept in ROM (never across a 256-byte page).
    AddrData { dst: u16, bytes: Vec<u8> },
    /// The two bytes at `dst` = the address of constant table `table`'s
    /// first byte (an index of [`super::Program::tables`]), for a read of
    /// a table's rows, or of a top-level `let` holding records or arrays,
    /// through a cursor (patterns.md Errata 240, 985). Such a
    /// table is kept in ROM0, which every bank sees.
    TableAddr { dst: u16, table: usize },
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
    /// [`Op::Shift`] by the count in `count`, a byte at most the width
    /// (the lowering holds a computed count to it first), read as the op
    /// starts: `dst` shifts one bit a pass that many times.
    ShiftBy {
        dst: Operand,
        left: bool,
        count: Operand,
    },
    /// K11: request sound effect `id` (its index among the program's
    /// `sfx`, from 1) for this tick.
    Play(u8),
    /// A `music` statement (04 §7a ▸ Music; ldh-gb music.rs): the state
    /// words it changes, and the song the driver starts as the tick
    /// publishes.
    Music(super::MusicOp),
    /// `r.push(v)` (patterns.md Errata 37): the item in the ring's buffer
    /// goes on top; a full ring first drops its oldest item.
    RingPush { ring: Ring },
    /// `r.pop()`: `ok` = 1 and the top item taken off into the ring's
    /// buffer, or `ok` = 0 when the ring is empty (its `none`).
    RingPop { ring: Ring, ok: Operand },
    /// An `await fade`'s step (patterns.md Errata 111): the palettes
    /// shifted `n` (0 to 3) toward the blank color from this tick's frame.
    Shade(u8),
    /// `bg.pal = NAME` (04 §7 ▸ The background's palette): the
    /// background's palette for this tick's frame on, until the scene
    /// ends, [`super::Program::palettes`]'s `i`-th.
    BgPal(usize),
    /// A built-in text wait's start: its state set for its first step
    /// ([`super::Program::text_waits`]'s index).
    TextWaitStart(usize),
    /// A `say` or `dialog` whose text is known only at its `await` (holes,
    /// or a stored text in a program that stores a template with holes or
    /// whose saved set holds text),
    /// before its [`Op::TextWaitStart`]: `pieces` formatted into the
    /// site's glyph buffer ([`super::DynSay`]), which the step wraps into
    /// pages at run time (ldh-gb textwait.asm ▸ TwNextLine).
    TextWaitFormat { site: usize, pieces: Vec<TextPiece> },
    /// A stored template's copy of a text local's or parameter's glyphs
    /// (04 Revision 1133): the text value at `src` shown, up to 128
    /// glyphs, into `dst + 1` on, their count at `dst`.
    TextCopy { dst: u16, src: u16 },
    /// One step of a text wait, in the tick of its start and each later
    /// tick its trail runs: `done` = 1 when it ended in this step, else 0.
    TextWaitStep { site: usize, done: Operand },
    /// A `menu`'s or dialog choice's result, once its wait has ended: its
    /// `Choice` (04 §9) as a union's leaves, `tag` 0 for `.Pick(index)`
    /// and 1 for `.Back`, `index` the item picked (patterns.md Errata 127).
    TextWaitResult {
        site: usize,
        tag: Operand,
        index: Operand,
    },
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
    /// `save(slot)` (05 ▸ Save/SRAM): the `saved` vars into the slot of
    /// SRAM, in ldh-ir's `.sav` format ([`super::Program::saves`]).
    Save { slot: Operand },
    /// `restore(slot)`: each `saved` var whose record the slot holds takes
    /// it; `ok` = 1, or 0 and nothing written for a slot with no good save.
    Restore { slot: Operand, ok: Option<Operand> },
    /// `dst = has_save(slot)`.
    HasSave { slot: Operand, dst: Operand },
    /// `sprite.part = value` (04 §7 ▸ Sprite parts): parted sprite
    /// `sprite` (its index among the program's parted sprites, by asset
    /// index) takes `value` as part `part`'s variant in its look's byte at
    /// `look`; where the build holds the sprite's composed art
    /// ([`super::SpriteParts`]), a changed variant also streams the part's
    /// slots, or loads them all at once with the display off.
    PartSet {
        sprite: u8,
        part: u8,
        look: u16,
        value: Operand,
    },
    /// `dst = sprite.pending`: some part of parted sprite `sprite` has
    /// tiles still to stream.
    PartPending { sprite: u8, dst: Operand },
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
    /// A block copy (patterns.md Errata 466): `bytes` bytes of constant
    /// table `table`, from its byte `from`, to the work RAM from address
    /// `to`; `from` and `to` are `u16`s, each a `Tmp`, an `Abs` or a
    /// constant. A banked game switches the table's bank in once.
    CopyTable {
        table: usize,
        from: Operand,
        to: Operand,
        bytes: u16,
    },
    /// A raster band's value `src` (a `u8`) for screen line `line` (a
    /// `u8`), into the page of `axis` that is not shown (04 §7 ▸ Raster
    /// bands; ldh-gb raster.asm).
    BandStore {
        axis: super::Axis,
        line: Operand,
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
        /// Inside an `allow tear` block (question 518): every write the
        /// handlers it enters make before they wait opts its tick's group
        /// in to tearing, as the interpreter's opt-in follows the emit's
        /// handlers (patterns.md Errata 261).
        #[serde(default, skip_serializing_if = "is_false")]
        tear: bool,
    },
    /// T16: OR in the site's bit; a pooled `others` site stores its slot
    /// in `wSuspOwner` first.
    SuspendSet(SiteIx),
    /// T16 at the body's end: clear the site's bit alone.
    SuspendClear(SiteIx),
    /// A fade's start (05 ▸ Fades and flicker, Revision 55; patterns.md
    /// Errata 81): from the next tick on, the runtime's fade step shifts
    /// the palette shadows by ⌊3i ÷ n⌋ after the i-th tick (`Out`), or
    /// back from 3 (`In`); `n` is at least 1.
    Fade { way: Fading, n: u16 },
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
    /// A walk whose body waits (patterns.md Errata 256): at its entry,
    /// `group`'s slots' generations into the owner's bytes from `at`.
    ForSnap { group: usize, at: u16 },
    /// At a wait in that walk's body: its cursor parked from `at`.
    ForPark {
        body: BlockId,
        done: BlockId,
        at: u16,
    },
    /// At that wait's resume: the walk taken up from `at`.
    ForResume {
        body: BlockId,
        done: BlockId,
        at: u16,
    },
    /// `for (i, a) in pool`, at the start of the body of the walk that
    /// `body` and `done` name: `dst`, a `u8`, = the slot number of the
    /// member the walk is on (04 ▸ 3: `i` counts the slots, a free or
    /// killed one included), which the walk's remaining count gives.
    ForIndex {
        dst: Operand,
        body: BlockId,
        done: BlockId,
    },
    /// K9 (patterns.md Errata 13): a fixed-font text's glyphs, piece by
    /// piece, queued as one write from `address` in video memory on the
    /// write queue's visible lane (04 §7), its tick's group opted in to
    /// tearing when `allow_tear`. With `run`, `address` is the map's base
    /// and the cell is found when the text runs.
    Text {
        address: u16,
        pieces: Vec<TextPiece>,
        #[serde(default, skip_serializing_if = "is_false")]
        allow_tear: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        run: Option<TextRun>,
    },
    /// `clear(bg)` and `clear(fixed)` (04 §7; question 812 (b); patterns.md
    /// Errata 230): `rows` rows of the hardware map from `address`, a map
    /// row apart, each `length` cells of the game font's space (the blank
    /// tile in a font without one), queued as one fill record a row on
    /// the visible lane, its tick's group opted in to tearing when
    /// `allow_tear`. Each row is one fill: within a page and at most the
    /// ring's `fill_max`.
    FillRows {
        address: u16,
        length: u8,
        rows: u8,
        #[serde(default, skip_serializing_if = "is_false")]
        allow_tear: bool,
    },
    /// `blit(picture, col, row)` (04 §7; question 520 (a)): its picture
    /// queued on the visible lane from cell (`col`, `row`) of the first
    /// hardware map, one entry a tile row of its width, each cell its tile
    /// there; its tick's group opted in to tearing when `allow_tear`. `col`
    /// and `row` are `u8`s; a picture past the map's right or bottom edge
    /// stops the ROM, as the interpreter's debug check stops it.
    Blit {
        picture: BlitPicture,
        col: Operand,
        row: Operand,
        #[serde(default, skip_serializing_if = "is_false")]
        allow_tear: bool,
    },
    /// A canvas's drawing built-in (04 §7 ▸ Canvases): `canvas`, a `u8`
    /// handle (its index in [`super::Program::canvases`]), then `args` in
    /// parameter order, each a `u8`. Pixels outside the canvas are not
    /// drawn; an ink past 3 stops the ROM, as the interpreter stops.
    CanvasDraw {
        draw: super::CanvasDraw,
        canvas: Operand,
        args: Vec<Operand>,
    },
    /// A canvas's reading built-in or field into `dst`: `canvas` a `u8`
    /// handle, then `args`. A read outside the canvas, or an `extent`
    /// step other than 1 or -1, stops the ROM, as the interpreter stops.
    CanvasRead {
        read: super::CanvasRead,
        canvas: Operand,
        args: Vec<Operand>,
        dst: Operand,
    },
}

/// Which picture a [`Op::Blit`] draws (03 ▸ Asset handles): the one its
/// argument names at compile time, its index in [`super::Program::pictures`],
/// or a handle computed at run time, whose operand holds that index. A
/// picture value is its index among the program's pictures, as a map value
/// is its handle among the maps (`ldh-lower` blits.rs).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum BlitPicture {
    Fixed(usize),
    Computed(Operand),
}

impl BlitPicture {
    /// The operand it reads besides the column and the row.
    pub fn operands(&self) -> Option<&Operand> {
        match self {
            BlitPicture::Fixed(_) => None,
            BlitPicture::Computed(o) => Some(o),
        }
    }
}

fn is_false(b: &bool) -> bool {
    !*b
}

/// Which way a fade shifts the palettes: toward the blank color, or back.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Fading {
    Out,
    In,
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

/// Where a [`Op::Text`] whose column or row is known only when it runs
/// goes (04 §7; question 451): from cell (column, `row`) of the map at
/// the op's `address`, the interpreter's debug checks kept as stops on
/// the ROM. `row` is a screen row; the cell's map row is `row` less
/// `first_row`, and a row outside `first_row..first_row + rows`, or a
/// text running on past the last of those rows, stops (the background's
/// are the map's 32 rows from 0; a fixed layer's the rows its window
/// shows, which it shows from the map's first).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TextRun {
    pub col: TextCol,
    pub row: Operand,
    pub first_row: u8,
    pub rows: u8,
}

/// A [`TextRun`]'s column.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextCol {
    /// A `u8` computed or known.
    At(Operand),
    /// `center`: (`width` − the glyphs the pieces wrote) ÷ 2, or 0 when
    /// they are wider (question 451).
    Center { width: u8 },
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
    /// A name by a byte's value: literal `names[v]` (an enum member's, a
    /// row's, `false`/`true`; 03 ▸ Templates ▸ Formats).
    Name { value: Operand, names: Vec<usize> },
    /// The stored text whose value starts at `address` (its descriptor's
    /// number, then its copies; [`super::TextDesc`]), shown as it shows now.
    /// Not an operand: liveness counts the place from the piece itself
    /// (`ldh-opt` ▸ ops::text_places), so a store that fills it stays.
    Stored { address: u16 },
    /// A fixed-point hole, `value` an `fx` or a `px`, shown by `show`
    /// (patterns.md Errata 241).
    Fixed { value: Operand, show: FixedShow },
    /// An integer hole of any type, `value` a `u8` to an `i32`, shown by
    /// `show` (`Places` is not an integer's): the formats a `U8` or a
    /// `U16` does not take, and every `u32` and signed hole (patterns.md
    /// Errata 320).
    Int { value: Operand, show: FixedShow },
    /// The text's glyphs written so far, from its buffer's start, each a
    /// game-font number in run `run`'s remap put as that font's number
    /// ([`super::FontRun::remap`]): a text in a declared font ends with
    /// one when a hole routine wrote the game font's digits in it.
    Remap { run: u8 },
}

/// How a fixed-point hole shows (03 ▸ Templates ▸ Formats; question 789;
/// ldh-tables decimal.rs, which both executors share).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FixedShow {
    /// The shortest decimal that reads back.
    Bare,
    /// `{x:.N}`: N decimals, rounded half away from zero.
    Places(u8),
    /// `{x:W}`: the bare decimal right-aligned in W cells by spaces.
    Width(u8),
    /// `{x:0W}`: the bare decimal zero-padded to W cells after its sign.
    Zero(u8),
    /// `{x:+}`: the bare decimal, `+` before one with no `-`.
    Plus,
}

impl FixedShow {
    /// The most cells a hole of a `bytes`-byte value (2 an `fx`, 3 a
    /// `px`) shows so: a whole part of at most 4 or 6 cells, its sign
    /// included (`-128`, `-32768`), and `.` with its decimals.
    pub fn width(self, bytes: u8) -> u16 {
        let whole: u16 = if bytes == 2 { 4 } else { 6 };
        let bare = whole + 4;
        match self {
            FixedShow::Bare | FixedShow::Plus => bare,
            FixedShow::Places(0) => whole,
            FixedShow::Places(n) => whole + 1 + u16::from(n),
            FixedShow::Width(w) | FixedShow::Zero(w) => bare.max(u16::from(w)),
        }
    }
}

impl FixedShow {
    /// The most cells an integer hole of `ty` shows so: its digits and a
    /// `-` (or the `+` of a format `+`), or its width.
    pub fn int_width(self, ty: ldh_tables::Scalar) -> u16 {
        let digits: u16 = match ty.bytes() {
            1 => 3,
            2 => 5,
            _ => 10,
        };
        let bare = digits + u16::from(ty.signed() || self == FixedShow::Plus);
        match self {
            FixedShow::Width(w) | FixedShow::Zero(w) => bare.max(u16::from(w)),
            _ => bare,
        }
    }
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
