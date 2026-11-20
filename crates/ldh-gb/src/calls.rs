//! The calls a block makes beside its rows (patterns.md §7): K3's spawn
//! with its arguments, and the temporaries an `emit` keeps around its call.

use ldh_ir::lir::Operand;

use crate::EmitError;
use crate::asm::{Asm, hex};
use crate::code::{load_byte, width};

/// K3: the group's spawn routine leaves `HL` the slot, or 0 when full;
/// each argument is then stored by `ref.f` rows. The new slot waits in
/// `BC` across each operand's load, which kills only `A` and `HL`: not on
/// the stack, where a `for` body's owner fields are read (F1's `pop hl` /
/// `push hl`). `H` holds the byte while `L` is made. A spawn whose kind
/// computes its defaults (`live_temps`) keeps that many bytes of
/// temporaries on the stack around the routine's call, as an `Op::Call`
/// does, taken back before an argument is read.
pub(crate) fn spawn(
    a: &mut Asm,
    group: usize,
    args: &[(u16, Operand)],
    ok: Option<&Operand>,
    at: Option<&Operand>,
    live_temps: u8,
) -> Result<(), EmitError> {
    save_temps(a, live_temps);
    a.op(format!("call Spawn_G{group}"));
    restore_temps(a, live_temps);
    // The arguments are loaded before `at` and `ok` are stored: an argument
    // may name either place (`r = spawn K()` then `spawn K(link: r)` has
    // forwarding read `r` from the second spawn's own `at`), and an op's
    // reads happen before its writes (review rv180 F3). The slot waits in
    // BC meanwhile.
    if !args.is_empty() {
        let full = a.fresh();
        a.op("ld b, h");
        a.op("ld c, l");
        a.op("ld a, h");
        a.op("or l");
        // `jp`: the stores take 8 bytes or more an argument byte, past
        // `jr`'s reach once a spawn has 15 or so (review rv126 F4).
        a.op(format!("jp z, {full}"));
        for (k, o) in args {
            for i in 0..width(o) {
                load_byte(a, o, i);
                a.op("ld h, a");
                a.op("ld a, c");
                a.op(format!("add {}", k + i));
                a.op("ld l, a");
                a.op("ld a, h");
                a.op("ld h, b");
                a.op("ld [hl], a");
            }
        }
        a.label(full);
        a.op("ld h, b");
        a.op("ld l, c");
    }
    if let Some(at) = at {
        // A spawn as a value: the new slot's address, or 0.
        a.op("ld a, l");
        store_keeping_hl(a, at, 0, "slot")?;
        a.op("ld a, h");
        store_keeping_hl(a, at, 1, "slot")?;
    }
    if let Some(ok) = ok {
        // Whether a slot was found, for the spawn's `else`: `HL` != 0.
        a.op("ld a, h");
        a.op("or l");
        a.op("ld a, 0");
        a.op("jr z, @+3");
        a.op("inc a");
        store_keeping_hl(a, ok, 0, "result")?;
    }
    Ok(())
}

/// Byte `i` of `o`, a temporary (spilled or not), = `A`, leaving `HL`
/// alone.
fn store_keeping_hl(a: &mut Asm, o: &Operand, i: u16, what: &str) -> Result<(), EmitError> {
    match o {
        Operand::Tmp { index, .. } => a.op(format!("ldh [hT0 + {}], a", u16::from(*index) + i)),
        Operand::Abs { address, .. } => a.op(format!("ld [{}], a", hex(address + i))),
        _ => {
            return Err(EmitError::Lir(format!(
                "a spawn's {what} outside a temporary"
            )));
        }
    }
    Ok(())
}

/// The temporaries' first `n` bytes onto the stack, two a push, around an
/// `emit`'s call; [`restore_temps`] takes them back in reverse.
/// K2: the two bytes at `dst` = the address of `of`'s first byte. Records
/// never cross a page, so an offset adds to the low byte alone.
pub(crate) fn addr(a: &mut Asm, dst: u16, of: &Operand) -> Result<(), EmitError> {
    let store_hl = |a: &mut Asm| {
        a.op("ld a, l");
        a.op(format!("ld [{}], a", hex(dst)));
        a.op("ld a, h");
        a.op(format!("ld [{}], a", hex(dst + 1)));
    };
    match of {
        Operand::Abs { address, .. } => {
            a.op(format!("ld a, LOW({})", hex(*address)));
            a.op(format!("ld [{}], a", hex(dst)));
            a.op(format!("ld a, HIGH({})", hex(*address)));
            a.op(format!("ld [{}], a", hex(dst + 1)));
        }
        Operand::Base { offset, .. } => {
            a.op("ld a, e");
            if *offset != 0 {
                a.op(format!("add {offset}"));
            }
            a.op(format!("ld [{}], a", hex(dst)));
            a.op("ld a, d");
            a.op(format!("ld [{}], a", hex(dst + 1)));
        }
        Operand::Saved { offset, .. } => {
            crate::code::saved_hl(a, *offset);
            store_hl(a);
        }
        Operand::Other { offset, .. } => {
            crate::code::other_hl(a, *offset);
            store_hl(a);
        }
        Operand::Ind { ptr, offset, .. } => {
            crate::code::ind_hl(a, *ptr, *offset);
            store_hl(a);
        }
        other => {
            return Err(EmitError::Lir(format!("the address of {other:?}")));
        }
    }
    Ok(())
}

pub(crate) fn save_temps(a: &mut Asm, n: u8) {
    for i in (0..n).step_by(2) {
        a.op(format!("ldh a, [hT0 + {i}]"));
        a.op("ld c, a");
        if i + 1 < n {
            a.op(format!("ldh a, [hT0 + {}]", i + 1));
            a.op("ld b, a");
        }
        a.op("push bc");
    }
}

pub(crate) fn restore_temps(a: &mut Asm, n: u8) {
    let starts: Vec<u8> = (0..n).step_by(2).collect();
    for &i in starts.iter().rev() {
        a.op("pop bc");
        a.op("ld a, c");
        a.op(format!("ldh [hT0 + {i}], a"));
        if i + 1 < n {
            a.op("ld a, b");
            a.op(format!("ldh [hT0 + {}], a", i + 1));
        }
    }
}

/// C12: `dst` = the condition as a bool, 0 or 1.
pub(crate) fn set(a: &mut Asm, dst: &Operand, cond: &ldh_ir::lir::Cond) -> Result<(), EmitError> {
    let f = a.fresh();
    let done = a.fresh();
    crate::cond::cond_jump(a, cond, false, &f)?;
    a.op("ld a, 1");
    a.op(format!("jr {done}"));
    a.label(f);
    a.op("xor a");
    a.label(done);
    crate::code::store_byte(a, dst, 0)
}

/// K12 with constant bounds: `call Rand0` / `ld b, count` / `ld c, lo` /
/// `call Range`, A into `dst`.
pub(crate) fn rand(a: &mut Asm, dst: &Operand, lo: u8, hi: u8) -> Result<(), EmitError> {
    let count = (u16::from(hi) - u16::from(lo) + 1) & 0xFF;
    a.op("call Rand0");
    a.op(format!("ld b, {count}"));
    a.op(format!("ld c, {lo}"));
    a.op("call Range");
    crate::code::store_byte(a, dst, 0)
}
