//! What an op reads, writes and touches besides, as the passes need it:
//! which bytes a pass may track exactly (temporaries, and private frames),
//! and which ops have effects beyond their operands.

use ldh_ir::lir::{
    Arith, Cond, FrameSpan, MusicOp, Op, Operand, Program, Term, TextCol, TextPiece,
};
use ldh_tables::Scalar;

/// A byte the passes track exactly: a temporary's, or a private frame's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Loc {
    Tmp(u8),
    Mem(u16),
}

/// The bytes of the routines' frames that nothing reaches but direct
/// operands: each frame up to the first byte an `Addr` takes the address
/// of, an array or ring starts at, or an address is named as a constant
/// (a computed index's cursor start: indexed.rs ▸ `point` sums an `Imm`).
/// What a pointer or an index reaches from such a byte lies at or above
/// it, within the frame (a record, an array, a ring's words; the frames
/// are separate words, frames.rs), so the bytes below it are named only by
/// direct operands: their routine's body (and the copies inlining made of
/// it), its callers' stores of arguments and reads of `ret`, and, once
/// specialization has renamed a store through an `inout` pointer that
/// always points at a local as that local, the callee that stores there
/// (review rv139 F1). That a byte is private says no pointer reaches it,
/// not that its routine alone names it: so a routine's `return` leaves
/// live every byte a caller reads after the call, in whatever frame
/// (live.rs ▸ call_exits). Every call stores its arguments first, so
/// nothing in them outlives an activation (06 ▸ Frames; patterns.md
/// Errata 18, 19).
#[derive(Clone, Debug, Default)]
pub struct Private {
    /// By routine index: its frame's private bytes, from its start, when
    /// there are any.
    frames: Vec<Option<FrameSpan>>,
    /// One bit an address: whether it lies in some frame of `frames`,
    /// which [`Private::contains`] asks for every operand of every op.
    bits: Vec<u64>,
}

impl Private {
    pub fn of(p: &Program) -> Private {
        let mut frames: Vec<Option<FrameSpan>> = p.routines.iter().map(|r| r.frame).collect();
        let mut exposed = Vec::new();
        let units = p
            .scripts
            .iter()
            .flat_map(|s| &s.blocks)
            .chain(p.routines.iter().flat_map(|r| &r.blocks));
        for b in units {
            for op in &b.ops {
                match op {
                    Op::Addr {
                        of: Operand::Abs { address, .. },
                        ..
                    } => exposed.push(*address),
                    Op::LoadAt {
                        array: ldh_ir::lir::ArrayAt::Ram(a),
                        ..
                    }
                    | Op::StoreAt { array: a, .. } => exposed.push(*a),
                    // A block copy writes through the address `to` holds.
                    Op::CopyTable { to, .. } => exposed.extend(address_constant(to)),
                    Op::RingPush { ring } | Op::RingPop { ring, .. } => {
                        exposed.push(ring.head);
                        exposed.push(ring.items);
                        exposed.push(ring.buf);
                    }
                    // A frame's address as a constant reaches the frame as
                    // an `Addr` does: a computed index sets its cursor from
                    // one (indexed.rs ▸ `point`), and a pointer word may
                    // hold one.
                    Op::Bin { a, b, .. } => {
                        exposed.extend(address_constant(a));
                        exposed.extend(address_constant(b));
                    }
                    Op::Copy { src, .. } | Op::Cast { src, .. } => {
                        exposed.extend(address_constant(src))
                    }
                    _ => {}
                }
            }
        }
        for a in exposed {
            for f in frames.iter_mut() {
                if let Some(s) = f
                    && within(*s, a)
                {
                    s.bytes = a - s.address;
                    if s.bytes == 0 {
                        *f = None;
                    }
                }
            }
        }
        let mut bits = vec![0u64; 1 << 10];
        for s in frames.iter().flatten() {
            for a in u32::from(s.address)..u32::from(s.address) + u32::from(s.bytes) {
                if let Some(word) = bits.get_mut((a >> 6) as usize) {
                    *word |= 1 << (a & 63);
                }
            }
        }
        Private { frames, bits }
    }

    pub fn contains(&self, a: u16) -> bool {
        self.bits
            .get(usize::from(a >> 6))
            .is_some_and(|w| w >> (a & 63) & 1 == 1)
    }

    /// Routine `r`'s frame's private bytes, when it has any.
    pub fn frame(&self, r: usize) -> Option<FrameSpan> {
        self.frames.get(r).copied().flatten()
    }
}

fn within(s: FrameSpan, a: u16) -> bool {
    a >= s.address && u32::from(a) < u32::from(s.address) + u32::from(s.bytes)
}

/// `o` as an address named by a constant: a `u16` immediate. Whether it
/// names a frame is [`within`]'s test; a value that names none exposes
/// nothing.
fn address_constant(o: &Operand) -> Option<u16> {
    match o {
        Operand::Imm {
            value,
            ty: Scalar::U16,
        } => u16::try_from(*value).ok(),
        _ => None,
    }
}

/// The bytes `o` names, when its address is fixed: a temporary's or an
/// absolute place's, as (is a temporary, first, count).
fn span(o: &Operand) -> Option<(bool, u32, u32)> {
    match o {
        Operand::Tmp { index, ty } => Some((true, u32::from(*index), ty.bytes() as u32)),
        Operand::Abs { address, ty } => Some((false, u32::from(*address), ty.bytes() as u32)),
        _ => None,
    }
}

/// Whether two places of fixed bytes share one.
pub fn overlap(a: &Operand, b: &Operand) -> bool {
    match (span(a), span(b)) {
        (Some((ta, a0, an)), Some((tb, b0, bn))) => ta == tb && a0 < b0 + bn && b0 < a0 + an,
        _ => false,
    }
}

pub fn width(o: &Operand) -> u16 {
    o.ty().bytes() as u16
}

/// The bytes of `o` when a pass tracks them exactly: a temporary, or an
/// absolute place in a private frame.
pub fn tracked(o: &Operand, private: &Private) -> Option<Vec<Loc>> {
    match o {
        Operand::Tmp { index, ty } => Some(
            (0..ty.bytes() as u8)
                .map(|i| Loc::Tmp(index.wrapping_add(i)))
                .collect(),
        ),
        Operand::Abs { address, ty } if private.contains(*address) => Some(
            (0..ty.bytes() as u16)
                .map(|i| Loc::Mem(address.wrapping_add(i)))
                .collect(),
        ),
        _ => None,
    }
}

/// Whether `o` is state no pass tracks: a place in memory other than a
/// private frame (an owner's field, a `var`, a slot, a pointer's target).
pub fn memory(o: &Operand, private: &Private) -> bool {
    match o {
        Operand::Imm { .. } | Operand::Tmp { .. } => false,
        Operand::Abs { address, .. } => !private.contains(*address),
        _ => true,
    }
}

/// The two bytes of a `rarg` pointer at `ptr`, when tracked.
pub fn ptr_locs(ptr: u16, private: &Private) -> Vec<Loc> {
    tracked(
        &Operand::Abs {
            address: ptr,
            ty: Scalar::U16,
        },
        private,
    )
    .unwrap_or_default()
}

/// What an op does beyond its explicit operands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    /// Nothing: it computes its destination from its sources.
    None,
    /// It writes state no operand names (a slot, the queue, the RNG, a
    /// record), but no temporary and no private frame.
    State,
    /// It runs other code (a routine, an event's handlers) or moves the
    /// base: any temporary past the saved ones, any frame and any state may
    /// change.
    Barrier,
}

pub fn effect(op: &Op) -> Effect {
    match op {
        Op::Copy { .. }
        | Op::Bin { .. }
        | Op::Cast { .. }
        | Op::Set { .. }
        | Op::Shift { .. }
        | Op::ShiftBy { .. }
        | Op::Addr { .. }
        | Op::AddrData { .. }
        | Op::TableAddr { .. }
        | Op::PropsAt { .. }
        | Op::TileAt { .. }
        | Op::LoadAt { .. } => Effect::None,
        Op::Call { .. }
        | Op::Emit { .. }
        | Op::LeaveFor
        // It reads the text place at `src` as a pointer would, which may
        // be a private frame's (text_store.rs ▸ text_address).
        | Op::TextCopy { .. }
        | Op::Fork { .. }
        | Op::Abort { .. }
        // A replacing spawn runs the replaced member's `finally` bodies
        // (ldh-gb recycle.rs), which keeps the temporaries but not the
        // frames of what they call.
        | Op::Recycle { .. }
        | Op::Spawn {
            live_temps: Some(_),
            ..
        } => Effect::Barrier,
        op if op.walks() => Effect::Barrier,
        _ => Effect::State,
    }
}

/// The longest text place a `TextCopy` or a stored text names from its
/// address: a count and 128 glyphs.
pub const TEXT_BYTES: u16 = 129;

/// The text places `op` reads that are not operands: each `Stored` piece
/// of a `Text` or `TextWaitFormat` shows the value at its address, and a
/// `TextCopy` reads the text at its `src`. Liveness counts the place's
/// bytes as read (a proc's local text's store would otherwise look dead;
/// DeepSeek DX, PkkxZK, and its text-hole case).
pub fn text_places(op: &Op) -> Vec<u16> {
    if let Op::TextCopy { src, .. } = op {
        return vec![*src];
    }
    let pieces = match op {
        Op::Text { pieces, .. } | Op::TextWaitFormat { pieces, .. } => pieces,
        _ => return Vec::new(),
    };
    pieces
        .iter()
        .filter_map(|p| match p {
            TextPiece::Stored { address } => Some(*address),
            _ => None,
        })
        .collect()
}

/// Each operand `op` reads as a value (not `Addr`'s place, whose address
/// alone it takes, nor a destination it writes).
pub fn reads(op: &Op) -> Vec<&Operand> {
    let mut v = Vec::new();
    match op {
        Op::Copy { src, .. } | Op::Cast { src, .. } => v.push(src),
        Op::Bin { a, b, .. } => v.extend([a, b]),
        Op::Set { cond, .. } => cond_reads(cond, &mut v),
        Op::Spawn { args, .. } => v.extend(args.iter().map(|(_, o)| o)),
        Op::Shift { dst, .. } => v.push(dst),
        Op::ShiftBy { dst, count, .. } => v.extend([dst, count]),
        Op::PropsAt { map, cx, cy, .. } | Op::TileAt { map, cx, cy, .. } => v.extend([map, cx, cy]),
        Op::SetTile {
            map, cx, cy, tile, ..
        } => v.extend([map, cx, cy, tile]),
        Op::ClearEdits { map, .. } => v.push(map),
        Op::Blit {
            picture, col, row, ..
        } => {
            v.extend([col, row]);
            if let Some(o) = picture.operands() {
                v.push(o);
            }
        }
        Op::Save { slot } | Op::Restore { slot, .. } | Op::HasSave { slot, .. } => v.push(slot),
        Op::CanvasDraw { canvas, args, .. } | Op::CanvasRead { canvas, args, .. } => {
            v.push(canvas);
            v.extend(args);
        }
        Op::PartSet { value, .. } => v.push(value),
        Op::Music(MusicOp::Play(song)) => v.push(song),
        Op::LoadAt { index, .. } | Op::SlotOf { index, .. } => v.push(index),
        Op::StoreAt { index, src, .. } => v.extend([index, src]),
        Op::CopyTable { from, to, .. } => v.extend([from, to]),
        Op::BandStore { line, src, .. } => v.extend([line, src]),
        Op::RandSpan { lo, hi, .. } => v.extend([lo, hi]),
        Op::TextWaitFormat { pieces, .. } => {
            for p in pieces {
                match p {
                    TextPiece::Lit(_) | TextPiece::Stored { .. } | TextPiece::Remap { .. } => {}
                    TextPiece::U8(o)
                    | TextPiece::U16 { value: o, .. }
                    | TextPiece::Fixed { value: o, .. }
                    | TextPiece::Int { value: o, .. }
                    | TextPiece::Name { value: o, .. } => v.push(o),
                }
            }
        }
        Op::Text { pieces, run, .. } => {
            for p in pieces {
                match p {
                    TextPiece::Lit(_) | TextPiece::Stored { .. } | TextPiece::Remap { .. } => {}
                    TextPiece::U8(o)
                    | TextPiece::U16 { value: o, .. }
                    | TextPiece::Fixed { value: o, .. }
                    | TextPiece::Int { value: o, .. }
                    | TextPiece::Name { value: o, .. } => v.push(o),
                }
            }
            if let Some(run) = run {
                if let TextCol::At(col) = &run.col {
                    v.push(col);
                }
                v.push(&run.row);
            }
        }
        _ => {}
    }
    v
}

/// [`reads`], mutable, for rewriting, each with its [`Slot`]; not a
/// shift's destination, which it reads in place.
pub fn reads_mut(op: &mut Op, f: &mut dyn FnMut(&mut Operand, Slot)) {
    match op {
        Op::Copy { src, .. } => f(src, Slot::Source),
        Op::Cast { src, .. } => f(src, Slot::Other),
        Op::ShiftBy { count, .. } => f(count, Slot::Other),
        Op::Bin { op, a, b, .. } => {
            f(a, Slot::Other);
            let slot = match op {
                Arith::Add | Arith::Sub | Arith::And | Arith::Or | Arith::Xor => Slot::Source,
                _ => Slot::Other,
            };
            f(b, slot);
        }
        Op::Set { cond, .. } => cond_reads_mut(cond, f),
        // Not a spawn that runs its kind's defaults: the backend reads its
        // arguments after that routine, so what a pass knows of a value at
        // the op (a copy's source, a constant) may no longer hold there.
        // The lowering gives such a spawn no arguments (spawn_args.rs ▸
        // spawn_late stores them through `wRefAt`), so this guards LIR
        // the lowering does not make.
        Op::Spawn {
            args,
            live_temps: None,
            ..
        } => args.iter_mut().for_each(|(_, o)| f(o, Slot::Other)),
        // The map rows load each operand a byte at a time (ldh-gb maps.rs).
        Op::PropsAt { map, cx, cy, .. } | Op::TileAt { map, cx, cy, .. } => {
            f(map, Slot::Source);
            f(cx, Slot::Source);
            f(cy, Slot::Source);
        }
        Op::SetTile {
            map, cx, cy, tile, ..
        } => {
            f(map, Slot::Source);
            f(cx, Slot::Source);
            f(cy, Slot::Source);
            f(tile, Slot::Source);
        }
        Op::ClearEdits { map, .. } => f(map, Slot::Source),
        // The blit loads each operand a byte at a time (ldh-gb pictures.rs).
        Op::Blit {
            picture, col, row, ..
        } => {
            f(col, Slot::Source);
            f(row, Slot::Source);
            if let ldh_ir::lir::BlitPicture::Computed(o) = picture {
                f(o, Slot::Source);
            }
        }
        // The canvas rows load each operand a byte at a time (ldh-gb
        // canvases.rs).
        Op::CanvasDraw { canvas, args, .. } | Op::CanvasRead { canvas, args, .. } => {
            f(canvas, Slot::Source);
            for a in args {
                f(a, Slot::Source);
            }
        }
        // The save rows load the slot a byte at a time (ldh-gb saves.rs).
        Op::Save { slot } | Op::Restore { slot, .. } | Op::HasSave { slot, .. } => {
            f(slot, Slot::Source);
        }
        // The part's routine loads the value a byte at a time (ldh-gb
        // parts.rs).
        Op::PartSet { value, .. } => f(value, Slot::Source),
        Op::Music(MusicOp::Play(song)) => f(song, Slot::Other),
        Op::LoadAt { index, .. } | Op::SlotOf { index, .. } => f(index, Slot::Other),
        Op::StoreAt { index, src, .. } => {
            f(index, Slot::Other);
            f(src, Slot::Other);
        }
        // block_copy.rs loads each a byte at a time, constants included.
        Op::CopyTable { from, to, .. } => {
            f(from, Slot::Source);
            f(to, Slot::Source);
        }
        // raster.rs loads each through `A` alone, as StoreAt does.
        Op::BandStore { line, src, .. } => {
            f(line, Slot::Other);
            f(src, Slot::Other);
        }
        // ldh-gb rand_spans.rs loads each a byte at a time.
        Op::RandSpan { lo, hi, .. } => {
            f(lo, Slot::Source);
            f(hi, Slot::Source);
        }
        Op::TextWaitFormat { pieces, .. } => {
            for p in pieces {
                match p {
                    TextPiece::Lit(_) | TextPiece::Stored { .. } | TextPiece::Remap { .. } => {}
                    TextPiece::U8(o)
                    | TextPiece::U16 { value: o, .. }
                    | TextPiece::Fixed { value: o, .. }
                    | TextPiece::Int { value: o, .. }
                    | TextPiece::Name { value: o, .. } => f(o, Slot::Other),
                }
            }
        }
        Op::Text { pieces, run, .. } => {
            for p in pieces {
                match p {
                    TextPiece::Lit(_) | TextPiece::Stored { .. } | TextPiece::Remap { .. } => {}
                    TextPiece::U8(o)
                    | TextPiece::U16 { value: o, .. }
                    | TextPiece::Fixed { value: o, .. }
                    | TextPiece::Int { value: o, .. }
                    | TextPiece::Name { value: o, .. } => f(o, Slot::Other),
                }
            }
            if let Some(run) = run {
                if let TextCol::At(col) = &mut run.col {
                    f(col, Slot::Other);
                }
                f(&mut run.row, Slot::Other);
            }
        }
        _ => {}
    }
}

/// Where a read operand sits, which says whether a constant may stand in
/// for it: the backend takes an immediate as a copy's source, a binary
/// op's second operand, a compare's second operand, as the lowering
/// makes them, and any operand of a map read or `settile`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    Source,
    Other,
}

fn cond_reads<'a>(c: &'a Cond, v: &mut Vec<&'a Operand>) {
    match c {
        Cond::Truthy(o) => v.push(o),
        Cond::Compare { a, b, .. } => v.extend([a, b]),
        Cond::Button { .. } => {}
        Cond::Not(c) => cond_reads(c, v),
    }
}

fn cond_reads_mut(c: &mut Cond, f: &mut dyn FnMut(&mut Operand, Slot)) {
    match c {
        Cond::Truthy(o) => f(o, Slot::Other),
        Cond::Compare { a, b, .. } => {
            f(a, Slot::Other);
            f(b, Slot::Source);
        }
        Cond::Button { .. } => {}
        Cond::Not(c) => cond_reads_mut(c, f),
    }
}

/// The operands a terminator reads.
pub fn term_reads(t: &Term) -> Vec<&Operand> {
    let mut v = Vec::new();
    match t {
        Term::If { cond, .. } => cond_reads(cond, &mut v),
        Term::WaitTicksOf { n, .. } => v.push(n),
        _ => {}
    }
    v
}

pub fn term_reads_mut(t: &mut Term, f: &mut dyn FnMut(&mut Operand, Slot)) {
    match t {
        Term::If { cond, .. } => cond_reads_mut(cond, f),
        Term::WaitTicksOf { n, .. } => f(n, Slot::Source),
        _ => {}
    }
}

/// The destinations `op` writes: its `dst` or `ok`, and `Addr`'s two
/// pointer bytes as a `u16` place.
pub fn writes(op: &Op) -> Vec<Operand> {
    match op {
        Op::Copy { dst, .. }
        | Op::Bin { dst, .. }
        | Op::Cast { dst, .. }
        | Op::Set { dst, .. }
        | Op::Rand { dst, .. }
        | Op::RandSpan { dst, .. }
        | Op::ForIndex { dst, .. }
        | Op::Shift { dst, .. }
        | Op::ShiftBy { dst, .. }
        | Op::PropsAt { dst, .. }
        | Op::TileAt { dst, .. }
        | Op::LoadAt { dst, .. }
        | Op::SlotOf { dst, .. } => vec![dst.clone()],
        Op::Spawn { ok, at, .. } => ok.iter().chain(at).cloned().collect(),
        Op::RingPop { ok, .. }
        | Op::Restore { ok: Some(ok), .. }
        | Op::HasSave { dst: ok, .. }
        | Op::PartPending { dst: ok, .. }
        | Op::CanvasRead { dst: ok, .. }
        | Op::TextWaitStep { done: ok, .. } => vec![ok.clone()],
        Op::TextWaitResult { tag, index, .. } => vec![tag.clone(), index.clone()],
        Op::Addr { dst, .. } | Op::AddrData { dst, .. } | Op::TableAddr { dst, .. } => {
            vec![Operand::Abs {
                address: *dst,
                ty: Scalar::U16,
            }]
        }
        _ => Vec::new(),
    }
}

/// The one destination an op of [`Effect::None`] writes whole, mutable.
pub fn dst_mut(op: &mut Op) -> Option<&mut Operand> {
    match op {
        Op::Copy { dst, .. }
        | Op::Bin { dst, .. }
        | Op::Cast { dst, .. }
        | Op::Set { dst, .. }
        | Op::Shift { dst, .. }
        | Op::ShiftBy { dst, .. }
        | Op::PropsAt { dst, .. }
        | Op::TileAt { dst, .. }
        | Op::LoadAt { dst, .. } => Some(dst),
        _ => None,
    }
}

/// Every operand of `op` whose address (not value) it uses: a `rarg`
/// destination or place reads its pointer's bytes.
pub fn pointers(op: &Op) -> Vec<u16> {
    let mut v = Vec::new();
    let mut add = |o: &Operand| {
        if let Operand::Ind { ptr, .. } = o {
            v.push(*ptr);
        }
    };
    for o in reads(op) {
        add(o);
    }
    for o in writes(op) {
        add(&o);
    }
    if let Op::Addr { of, .. } = op {
        add(of);
    }
    v
}

/// Every operand of `op`, places and values, mutable: for a rewrite that
/// renames a place everywhere (temporary shifts), a defaults-running
/// spawn's arguments included.
pub fn all_mut(op: &mut Op, f: &mut dyn FnMut(&mut Operand)) {
    all_mut_at(op, f, true);
}

/// [`all_mut`] but for a spawn that runs its kind's defaults, whose
/// arguments the backend reads after that routine: for a rewrite that
/// speaks of the op's own point in the code (address forwarding).
pub fn early_mut(op: &mut Op, f: &mut dyn FnMut(&mut Operand)) {
    all_mut_at(op, f, false);
}

fn all_mut_at(op: &mut Op, f: &mut dyn FnMut(&mut Operand), late: bool) {
    reads_mut(op, &mut |o, _| f(o));
    match op {
        Op::Copy { dst, .. }
        | Op::Bin { dst, .. }
        | Op::Cast { dst, .. }
        | Op::Set { dst, .. }
        | Op::Rand { dst, .. }
        | Op::RandSpan { dst, .. }
        | Op::ForIndex { dst, .. }
        | Op::Shift { dst, .. }
        | Op::ShiftBy { dst, .. }
        | Op::PropsAt { dst, .. }
        | Op::TileAt { dst, .. }
        | Op::LoadAt { dst, .. }
        | Op::SlotOf { dst, .. } => f(dst),
        Op::Spawn {
            args,
            ok,
            at,
            live_temps,
            ..
        } => {
            if late && live_temps.is_some() {
                for (_, o) in args {
                    f(o);
                }
            }
            for o in ok.iter_mut().chain(at.iter_mut()) {
                f(o);
            }
        }
        Op::RingPop { ok, .. }
        | Op::Restore { ok: Some(ok), .. }
        | Op::HasSave { dst: ok, .. }
        | Op::PartPending { dst: ok, .. }
        | Op::CanvasRead { dst: ok, .. }
        | Op::TextWaitStep { done: ok, .. } => f(ok),
        Op::TextWaitResult { tag, index, .. } => {
            f(tag);
            f(index);
        }
        Op::Addr { of, .. } => f(of),
        _ => {}
    }
}

/// Every operand a terminator names, mutable.
pub fn term_all_mut(t: &mut Term, f: &mut dyn FnMut(&mut Operand)) {
    term_reads_mut(t, &mut |o, _| f(o));
}
