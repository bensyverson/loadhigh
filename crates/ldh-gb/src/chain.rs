//! W3 as one carry chain on flat operands (patterns.md Errata 71): the
//! wide rows' fast path, which [`crate::wide`] takes before its copy
//! through hWide.

use ldh_ir::lir::{Arith, Operand};

use crate::EmitError;
use crate::asm::Asm;
use crate::code::{byte_of, load_byte, store_byte, width};
use crate::wide::addressed;

/// Whether every byte of `o` is read (and, unless a constant, written) by
/// one instruction that leaves the flags alone: a constant, an absolute
/// place or a temporary (Errata 71). Any other class is reached through
/// `HL` by an addressing `add`.
pub(crate) fn flat(o: &Operand) -> bool {
    matches!(
        o,
        Operand::Imm { .. } | Operand::Abs { .. } | Operand::Tmp { .. }
    )
}

/// The byte range `o` covers, in one of two address spaces (work RAM and
/// the absolute places, or the temporaries), when it is a flat place.
fn span(o: &Operand) -> Option<(bool, u32, u32)> {
    let n = u32::from(width(o));
    match o {
        Operand::Abs { address, .. } => {
            let at = u32::from(*address);
            Some((at >= 0xFF00, at, at + n))
        }
        Operand::Tmp { index, .. } => {
            let at = u32::from(*index);
            Some((true, 0x1_0000 + at, 0x1_0000 + at + n))
        }
        _ => None,
    }
}

/// Whether writing `dst` byte by byte, low first, could change a byte of
/// `src` the chain has not read yet: they overlap but do not start at the
/// same byte. An absolute place in high RAM is taken to overlap every
/// temporary, whose addresses are the linker's.
fn overlaps_ahead(dst: &Operand, src: &Operand) -> bool {
    let (Some((dh, d0, d1)), Some((sh, s0, s1))) = (span(dst), span(src)) else {
        return false;
    };
    if dh && sh && (d0 >= 0x1_0000) != (s0 >= 0x1_0000) {
        return true;
    }
    d0 != s0 && d0 < s1 && s0 < d1
}

/// Which operand of a direct chain is reached through `HL`, if one is.
#[derive(Clone, Copy, PartialEq)]
enum Through {
    Neither,
    X,
    B,
}

/// `x += b` or `x -= b` on a place reached through `HL` (`x` the sum's
/// own destination) and a flat `b`: each byte is read, operated on and
/// written back through `HL`, which steps on by `inc l` with carry left
/// alone, so no byte makes the round trip through hWide that the general
/// row takes (`pos += vel` is this, a `px` and a `Cast` of an `fx`).
/// None, emitting nothing, for any other operator.
fn in_place(a: &mut Asm, op: Arith, x: &Operand, b: &Operand) -> Result<Option<bool>, EmitError> {
    let (first, rest) = match op {
        Arith::Add => ("add", "adc"),
        Arith::Sub => ("sub", "sbc"),
        _ => return Ok(None),
    };
    for i in 0..width(x) {
        let k = match b {
            Operand::Imm { value, .. } => Some(byte_of(*value, i)),
            _ => None,
        };
        // The right operand's byte first, in `C`: it touches neither `HL`
        // nor carry.
        if k.is_none() {
            load_byte(a, b, i);
            a.op("ld c, a");
        }
        if i == 0 {
            addressed(a, x, 0);
        } else {
            a.op(crate::code::step_hl(a, x, true));
            a.op("ld a, [hl]");
        }
        let mnemonic = if i == 0 { first } else { rest };
        match k {
            Some(k) => a.op(format!("{mnemonic} {k}")),
            None => a.op(format!("{mnemonic} c")),
        }
        a.op("ld [hl], a");
    }
    Ok(Some(true))
}

/// W3 as one carry chain with no copy through hWide (Errata 71), when
/// every byte can be loaded and stored without touching carry: `x`, `b`
/// and `dst` flat, or one of `x` and `b` reached through `HL` (stepped by
/// `inc l`) and `dst` a temporary, which no pointer reaches. A constant's
/// low zero bytes of a sum or difference are copied, its first other byte
/// starting the chain; a bitwise byte that keeps or clears every bit is
/// copied or zeroed. False, emitting nothing, when the operands do not
/// allow it.
pub(crate) fn direct(
    a: &mut Asm,
    op: Arith,
    dst: &Operand,
    x: &Operand,
    b: &Operand,
    saturated: Option<&str>,
) -> Result<bool, EmitError> {
    if dst == x
        && !flat(x)
        && flat(b)
        && saturated.is_none()
        && let Some(done) = in_place(a, op, x, b)?
    {
        return Ok(done);
    }
    let through = match (flat(x), flat(b)) {
        (true, true) => Through::Neither,
        (false, true) if matches!(dst, Operand::Tmp { .. }) => Through::X,
        (true, false) if matches!(dst, Operand::Tmp { .. }) => Through::B,
        _ => return Ok(false),
    };
    if !flat(dst) || overlaps_ahead(dst, x) || overlaps_ahead(dst, b) {
        return Ok(false);
    }
    let (first, rest) = match op {
        Arith::Add | Arith::SatAdd => ("add", "adc"),
        Arith::Sub | Arith::SatSub => ("sub", "sbc"),
        Arith::And => ("and", "and"),
        Arith::Or => ("or", "or"),
        Arith::Xor => ("xor", "xor"),
        _ => return Ok(false),
    };
    // Whether a carry may come into the byte: false until the chain's
    // first operation. A saturating chain always operates, since its
    // bound is chosen on the last carry.
    let mut started = false;
    for i in 0..width(dst) {
        let k = match b {
            Operand::Imm { value, .. } => Some(byte_of(*value, i)),
            _ => None,
        };
        // What the byte's operation is: none (x_i as it is), a clear, or
        // the mnemonic with its right operand.
        let unchanged = match (op, k) {
            (Arith::And, Some(0xFF)) | (Arith::Or | Arith::Xor, Some(0)) => true,
            (Arith::Add | Arith::Sub, Some(0)) => !started,
            _ => false,
        };
        let cleared = op == Arith::And && k == Some(0);
        if unchanged && dst == x && through == Through::Neither {
            continue;
        }
        // `A` = x_i, the right operand's byte in `C` unless a constant.
        match through {
            Through::Neither | Through::X => {
                if k.is_none() {
                    load_byte(a, b, i);
                    a.op("ld c, a");
                }
                if through == Through::X {
                    if i == 0 {
                        addressed(a, x, 0);
                    } else {
                        a.op(crate::code::step_hl(a, x, true));
                        a.op("ld a, [hl]");
                    }
                } else if !cleared {
                    load_byte(a, x, i);
                }
            }
            Through::B => {
                if i == 0 {
                    addressed(a, b, 0);
                } else {
                    a.op(crate::code::step_hl(a, b, true));
                    a.op("ld a, [hl]");
                }
                a.op("ld c, a");
                load_byte(a, x, i);
            }
        }
        if cleared {
            a.op("xor a");
        } else if !unchanged {
            let mnemonic = if started { rest } else { first };
            match k {
                Some(k) => a.op(format!("{mnemonic} {k}")),
                None => a.op(format!("{mnemonic} c")),
            }
            started = true;
        }
        store_byte(a, dst, i)?;
    }
    if let Some(bound) = saturated {
        let ok = a.fresh();
        a.op(format!("jr nc, {ok}"));
        a.op(format!("ld a, {bound}"));
        for i in 0..width(dst) {
            store_byte(a, dst, i)?;
        }
        a.label(&ok);
    }
    Ok(true)
}
