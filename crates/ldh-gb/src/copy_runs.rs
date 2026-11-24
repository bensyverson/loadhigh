//! A run of copies as one loop (patterns.md Errata 430). The lowering
//! moves a record or array a scalar leaf at a time (Errata 18 (1)), and M1
//! gives each byte a load and a store of its own: 6 bytes and 8 M-cycles a
//! byte from an absolute place, 12 to 15 bytes and 16 to 19 M through a
//! pointer (`rarg`, §1, again at every byte). A run of consecutive copies
//! that moves consecutive bytes to consecutive absolute bytes, from
//! absolute bytes or through one pointer at consecutive offsets, is one
//! loop instead: `HL` = the first source byte, `BC` = the first
//! destination byte, then `ld a, [hl+]` / `ld [bc], a` / `inc bc` /
//! `ld a, c` / `cp end` / `jr nz` (8 bytes, 12 M a byte), one such loop per
//! 256 bytes, `end` the low byte past the loop's last destination byte.
//!
//! It moves the same bytes in the same order as the copies did, each byte
//! read before it is written, so a run whose source and destination
//! overlap moves what the copies moved. `DE` (§1's base) is kept; `A`,
//! `BC`, `HL` and the flags die, which no row keeps across another. A run
//! through a pointer ends before a copy that stores to one of the
//! pointer's two bytes, since the copies after it read through the new
//! pointer. Only work RAM takes part (`$C000`–`$DFFF`), so no I/O register
//! is read or written in another order or time.
//!
//! When: a loop from absolute bytes costs 14 bytes and 5 + 12n M against
//! 6n bytes and 8n M inline, so it is never faster; it is taken from
//! [`FROM_ABS`] bytes, where it saves 82 bytes or more for 54% more
//! M-cycles, falling toward 50% as runs grow (69 M more at 16 bytes, under
//! 0.4% of a frame's 17,556).
//! Through a pointer, its setup is `rarg`'s once (10 to 12 M) and the
//! inline bytes cost 16 to 19 M each, so from [`FROM_IND`] bytes the loop
//! is no slower and smaller.

use ldh_ir::lir::{Op, Operand};

use crate::asm::{Asm, hex};

/// The fewest bytes from absolute places that loop.
pub const FROM_ABS: u16 = 16;

/// The fewest bytes through a pointer that loop.
pub const FROM_IND: u16 = 3;

/// Where a run's bytes come from.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Src {
    Abs(u16),
    Ind { ptr: u16, offset: u16 },
}

impl Src {
    /// The source `bytes` further on.
    fn plus(self, bytes: u16) -> Src {
        match self {
            Src::Abs(a) => Src::Abs(a.wrapping_add(bytes)),
            Src::Ind { ptr, offset } => Src::Ind {
                ptr,
                offset: offset.wrapping_add(bytes),
            },
        }
    }
}

/// A run of copies: its first source and destination bytes, and its
/// length in ops and in bytes.
struct Run {
    src: Src,
    dst: u16,
    ops: usize,
    bytes: u16,
}

/// Whether `bytes` bytes from `address` all lie in work RAM.
fn wram(address: u16, bytes: u16) -> bool {
    (0xC000..0xE000).contains(&address) && u32::from(address) + u32::from(bytes) <= 0xE000
}

/// One copy as (source, destination, bytes), when it may join a run.
fn piece(op: &Op) -> Option<(Src, u16, u16)> {
    let Op::Copy {
        dst: Operand::Abs { address: dst, ty },
        src,
    } = op
    else {
        return None;
    };
    let bytes = ty.bytes() as u16;
    if src.ty().bytes() as u16 != bytes || src.ty().frac() != ty.frac() || !wram(*dst, bytes) {
        return None;
    }
    let src = match src {
        Operand::Abs { address, .. } if wram(*address, bytes) => Src::Abs(*address),
        Operand::Ind { ptr, offset, .. } => Src::Ind {
            ptr: *ptr,
            offset: *offset,
        },
        _ => return None,
    };
    Some((src, *dst, bytes))
}

/// The longest run `ops` starts with, however short.
fn longest(ops: &[Op]) -> Option<Run> {
    let (src, dst, _) = piece(ops.first()?)?;
    let mut run = Run {
        src,
        dst,
        ops: 0,
        bytes: 0,
    };
    for op in ops {
        let Some((s, d, n)) = piece(op) else { break };
        let writes_ptr = match run.src {
            Src::Ind { ptr, .. } => d <= ptr.wrapping_add(1) && ptr < d.wrapping_add(n),
            Src::Abs(_) => false,
        };
        if s != run.src.plus(run.bytes)
            || d != run.dst.wrapping_add(run.bytes)
            || writes_ptr
            || run.bytes.checked_add(n).is_none()
        {
            break;
        }
        run.ops += 1;
        run.bytes += n;
    }
    (run.ops > 0).then_some(run)
}

/// The run of copies `ops` starts with, as (ops, bytes), when it is long
/// enough to loop.
pub fn run(ops: &[Op]) -> Option<(usize, u16)> {
    looped(ops).map(|r| (r.ops, r.bytes))
}

fn looped(ops: &[Op]) -> Option<Run> {
    let run = longest(ops)?;
    let from = match run.src {
        Src::Abs(_) => FROM_ABS,
        Src::Ind { .. } => FROM_IND,
    };
    (run.bytes >= from).then_some(run)
}

/// Emits the loop for the run `ops` starts with, if it is long enough,
/// and returns how many ops it took (0: none).
pub(crate) fn emit(a: &mut Asm, ops: &[Op]) -> usize {
    let Some(run) = looped(ops) else {
        return 0;
    };
    match run.src {
        Src::Abs(address) => a.op(format!("ld hl, {}", hex(address))),
        Src::Ind { ptr, offset } => crate::code::ind_hl(a, ptr, offset),
    }
    a.op(format!("ld bc, {}", hex(run.dst)));
    let mut done: u16 = 0;
    while done < run.bytes {
        let n = (run.bytes - done).min(256);
        done += n;
        let end = run.dst.wrapping_add(done) & 0xFF;
        let top = a.fresh();
        a.label(&top);
        a.op("ld a, [hl+]");
        a.op("ld [bc], a");
        a.op("inc bc");
        a.op("ld a, c");
        a.op(format!("cp {end}"));
        a.op(format!("jr nz, {top}"));
    }
    run.ops
}
