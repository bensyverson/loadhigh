//! Values wider than a byte: comparisons by C8–C11 as patterns.md
//! Errata 11 generalizes them to every width and both signednesses, and
//! `Cast` by W4–W6 generalized the same way.

use ldh_ir::lir::{Arith, Compare, Operand};

use crate::EmitError;
use crate::asm::Asm;
use crate::code::{a1, byte_of, load_byte, saved_hl, store_byte, width};

/// (true flag, false flag) after a subtraction chain or `cp`.
fn flags(op: Compare) -> (&'static str, &'static str) {
    match op {
        Compare::Eq => ("z", "nz"),
        Compare::Ne => ("nz", "z"),
        Compare::Lt | Compare::Le => ("c", "nc"),
        Compare::Gt | Compare::Ge => ("nc", "c"),
    }
}

/// The largest raw value of `x`'s type.
fn max_raw(x: &Operand) -> i64 {
    let bits = 8 * i64::from(width(x));
    if x.ty().signed() {
        (1 << (bits - 1)) - 1
    } else {
        (1 << bits) - 1
    }
}

/// A jump to `target` taken when `x op b` is `when`, both of one type
/// wider than a byte.
pub fn compare(
    a: &mut Asm,
    op: Compare,
    x: &Operand,
    b: &Operand,
    when: bool,
    target: &str,
) -> Result<(), EmitError> {
    // A constant goes on the right: `3 < x` is `x > 3`.
    if matches!(x, Operand::Imm { .. }) && !matches!(b, Operand::Imm { .. }) {
        let flipped = match op {
            Compare::Lt => Compare::Gt,
            Compare::Le => Compare::Ge,
            Compare::Gt => Compare::Lt,
            Compare::Ge => Compare::Le,
            o => o,
        };
        return compare(a, flipped, b, x, when, target);
    }
    let take = |a: &mut Asm, op: Compare| {
        let (t, f) = flags(op);
        a.op(format!("jp {}, {target}", if when { t } else { f }));
    };
    match op {
        Compare::Eq | Compare::Ne => {
            equal(a, x, b);
            take(a, op);
        }
        Compare::Lt | Compare::Ge => {
            less(a, x, b);
            take(a, op);
        }
        Compare::Le | Compare::Gt => {
            if let Operand::Imm { value, ty } = b {
                // C10: `x <= n` is `x < n + 1`; at the type's top it folds.
                if *value >= max_raw(x) {
                    if when == (op == Compare::Le) {
                        a.op(format!("jp {target}"));
                    }
                    return Ok(());
                }
                let next = Operand::Imm {
                    value: value + 1,
                    ty: *ty,
                };
                less(a, x, &next);
                take(
                    a,
                    if op == Compare::Le {
                        Compare::Lt
                    } else {
                        Compare::Ge
                    },
                );
            } else {
                // `x <= y` is `y >= x`, `x > y` is `y < x`.
                less(a, b, x);
                take(
                    a,
                    if op == Compare::Le {
                        Compare::Ge
                    } else {
                        Compare::Lt
                    },
                );
            }
        }
    }
    Ok(())
}

/// Z set when `x == b`: each byte pair XORed, the results ORed into `B`
/// (Errata 11, C14). A load kills `A` and `HL` only, so `B` and `C` hold.
fn equal(a: &mut Asm, x: &Operand, b: &Operand) {
    for i in 0..width(x) {
        let with = match b {
            Operand::Imm { value, .. } => format!("xor {}", byte_of(*value, i)),
            _ => {
                load_byte(a, b, i);
                a.op("ld c, a");
                "xor c".into()
            }
        };
        load_byte(a, x, i);
        a.op(with);
        if i > 0 {
            a.op("or b");
        }
        a.op("ld b, a");
    }
}

/// Carry set when `x < b`, by a subtraction chain over every byte, low
/// first, the high bytes of a signed type biased by `$80` before the chain
/// starts so no `xor` clears a borrow (C8, C9, C11; Errata 1 and 11).
fn less(a: &mut Asm, x: &Operand, b: &Operand) {
    let n = width(x);
    let hi = n - 1;
    let bias: u8 = if x.ty().signed() { 0x80 } else { 0 };
    let op_at = |i: u16| if i == 0 { "sub" } else { "sbc" };
    if let Operand::Imm { value, .. } = b {
        // C8, C9: x's bytes in place, its biased high byte in `B`.
        let addr = addressed(a, x, hi);
        biased(a, bias);
        a.op("ld b, a");
        if addr {
            for _ in 0..hi {
                a.op(crate::code::step_hl(a, x, false));
            }
        }
        for i in 0..n {
            let k = byte_of(*value, i);
            if i == hi {
                a.op("ld a, b");
                a.op(format!("{} {}", op_at(i), k ^ bias));
            } else {
                read(a, x, i, addr);
                a.op(format!("{} {k}", op_at(i)));
            }
        }
        return;
    }
    if crate::chain::flat(x) && crate::chain::flat(b) {
        // C11 on flat bytes (Errata 71): both biased high bytes wait in
        // `H` and `B`, and the lower bytes are loaded straight into the
        // chain, since no load of a flat byte touches the borrow.
        load_byte(a, x, hi);
        biased(a, bias);
        a.op("ld h, a");
        load_byte(a, b, hi);
        biased(a, bias);
        a.op("ld b, a");
        for i in 0..hi {
            load_byte(a, b, i);
            a.op("ld c, a");
            load_byte(a, x, i);
            a.op(format!("{} c", op_at(i)));
        }
        a.op("ld a, h");
        a.op(format!("{} b", op_at(hi)));
        return;
    }
    // C11: x's bytes to hWide (its high byte biased), b's biased high byte
    // in `B`, then b's lower bytes into `C` one by one through `HL`, whose
    // `inc l` keeps the borrow.
    for i in 0..n {
        load_byte(a, x, i);
        if i == hi {
            biased(a, bias);
        }
        a.op(format!("ldh [hWide + {i}], a"));
    }
    load_byte(a, b, hi);
    biased(a, bias);
    a.op("ld b, a");
    let addr = addressed(a, b, 0);
    for i in 0..n {
        if i == hi {
            a.op(format!("ldh a, [hWide + {i}]"));
            a.op(format!("{} b", op_at(i)));
        } else {
            read(a, b, i, addr);
            a.op("ld c, a");
            a.op(format!("ldh a, [hWide + {i}]"));
            a.op(format!("{} c", op_at(i)));
        }
    }
}

/// A signed high byte's bias, before any subtraction.
fn biased(a: &mut Asm, bias: u8) {
    if bias != 0 {
        a.op(format!("xor ${bias:02X}"));
    }
}

/// Byte `i` of `o` into `A`; if `o` is reached through `HL` (A1, F1), `HL`
/// is pointed at byte `i` and this returns true, so later bytes follow by
/// `inc l` (A2), which leaves carry alone, where A1's `add` would not.
pub(crate) fn addressed(a: &mut Asm, o: &Operand, i: u16) -> bool {
    match o {
        Operand::Base { offset, .. } => {
            a1(a, offset + i);
            a.op("ld a, [hl]");
            true
        }
        Operand::Saved { offset, .. } => {
            saved_hl(a, offset + i);
            a.op("ld a, [hl]");
            true
        }
        Operand::Other { offset, .. } => {
            crate::code::other_hl(a, offset + i);
            a.op("ld a, [hl]");
            true
        }
        Operand::Ind { ptr, offset, .. } => {
            crate::code::ind_hl(a, *ptr, offset + i);
            a.op("ld a, [hl]");
            true
        }
        _ => {
            load_byte(a, o, i);
            false
        }
    }
}

/// Byte `i` of `o` into `A` without touching carry: through `HL` (which
/// [`addressed`] left at byte `i`, stepping it on) or by an absolute load.
fn read(a: &mut Asm, o: &Operand, i: u16, through_hl: bool) {
    if through_hl {
        a.op("ld a, [hl]");
        a.op(crate::code::step_hl(a, o, true));
    } else {
        load_byte(a, o, i);
    }
}

/// `Cast` between numeric types (W4–W6 generalized, Errata 11): the
/// fraction byte copied or zeroed, the integer part's bytes copied low
/// first, then filled with the source's sign (signed) or zeros, or cut
/// (the ROM's casts are unchecked: 06 ▸ LIR). Dropping a fraction byte is
/// the floor W6 takes.
pub fn cast(a: &mut Asm, dst: &Operand, src: &Operand) -> Result<(), EmitError> {
    let (sf, df) = (frac_bytes(src), frac_bytes(dst));
    let (si, di) = (width(src) - sf, width(dst) - df);
    for j in 0..df {
        if sf > 0 {
            load_byte(a, src, j);
        } else {
            a.op("xor a");
        }
        store_byte(a, dst, j)?;
    }
    for k in 0..di {
        if k < si {
            load_byte(a, src, sf + k);
        } else if src.ty().signed() {
            load_byte(a, src, sf + si - 1);
            a.op("add a");
            a.op("sbc a");
        } else {
            a.op("xor a");
        }
        store_byte(a, dst, df + k)?;
    }
    Ok(())
}

fn frac_bytes(o: &Operand) -> u16 {
    (o.ty().frac() / 8) as u16
}

/// W3 generalized (Errata 12): `dst = x op b` over every byte, low first,
/// for `+`, `-` and the bitwise operators: x's bytes to `hWide`, then b's
/// byte by byte (through `HL` with `inc l`, or an absolute or immediate
/// load, none touching carry) into the chain, the result back in `hWide`,
/// then stored to `dst` by store rows.
pub fn bin(
    a: &mut Asm,
    op: Arith,
    dst: &Operand,
    x: &Operand,
    b: &Operand,
) -> Result<(), EmitError> {
    let n = width(dst);
    if width(x) != n || width(b) != n {
        return Err(EmitError::Lir("a wide Bin of mixed widths".into()));
    }
    // `+|` and `-|` of an unsigned value (patterns.md Errata 47): the
    // chain's sum or difference, then on its carry every byte the bound.
    let saturated = match op {
        Arith::SatAdd | Arith::SatSub if dst.ty().signed() => {
            return Err(EmitError::NoRow(format!("a signed {op:?}")));
        }
        Arith::SatAdd => Some("$FF"),
        Arith::SatSub => Some("0"),
        _ => None,
    };
    let m = |i: u16| match (op, i) {
        (Arith::Add | Arith::SatAdd, 0) => Some("add"),
        (Arith::Add | Arith::SatAdd, _) => Some("adc"),
        (Arith::Sub | Arith::SatSub, 0) => Some("sub"),
        (Arith::Sub | Arith::SatSub, _) => Some("sbc"),
        (Arith::And, _) => Some("and"),
        (Arith::Or, _) => Some("or"),
        (Arith::Xor, _) => Some("xor"),
        _ => None,
    };
    if m(0).is_none() {
        return Err(EmitError::NoRow(format!("a wide {op:?}")));
    }
    if crate::chain::direct(a, op, dst, x, b, saturated)? {
        return Ok(());
    }
    for i in 0..n {
        load_byte(a, x, i);
        a.op(format!("ldh [hWide + {i}], a"));
    }
    let addr = match b {
        Operand::Imm { .. } => false,
        _ => addressed(a, b, 0),
    };
    for i in 0..n {
        let mnemonic = m(i).unwrap_or("add");
        match b {
            Operand::Imm { value, .. } => {
                a.op(format!("ldh a, [hWide + {i}]"));
                a.op(format!("{mnemonic} {}", byte_of(*value, i)));
            }
            _ => {
                read(a, b, i, addr);
                a.op("ld c, a");
                a.op(format!("ldh a, [hWide + {i}]"));
                a.op(format!("{mnemonic} c"));
            }
        }
        a.op(format!("ldh [hWide + {i}], a"));
    }
    if let Some(bound) = saturated {
        let ok = a.fresh();
        a.op(format!("jr nc, {ok}"));
        a.op(format!("ld a, {bound}"));
        for i in 0..n {
            a.op(format!("ldh [hWide + {i}], a"));
        }
        a.label(&ok);
    }
    for i in 0..n {
        a.op(format!("ldh a, [hWide + {i}]"));
        store_byte(a, dst, i)?;
    }
    Ok(())
}
