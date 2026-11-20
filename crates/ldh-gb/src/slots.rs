//! `Op::SlotOf` (patterns.md Errata 250): a pool's subscript as a
//! reference. The group's slot addresses are a table kept in ROM (in a
//! section of its own, apart from `AddrData`'s page-aligned bytes); the index picks one, and its kind byte decides:
//! free (0), reserved this tick (bit 7) or killed this tick (bit 6) read
//! as 0, as F1's walk skips them, else the slot's address.

use ldh_ir::lir::{Operand, Program};

use crate::EmitError;
use crate::asm::Asm;
use crate::code::load_byte;

pub(crate) fn slot_of(
    a: &mut Asm,
    p: &Program,
    dst: &Operand,
    group: usize,
    index: &Operand,
) -> Result<(), EmitError> {
    let g = p
        .groups
        .get(group)
        .ok_or_else(|| EmitError::Lir(format!("no slot group {group}")))?;
    if !matches!(dst, Operand::Tmp { .. } | Operand::Abs { .. }) || dst.ty().bytes() != 2 {
        return Err(EmitError::Lir(
            "a slot's address outside a two-byte temporary or var".into(),
        ));
    }
    let bytes: Vec<u8> = g.slots.iter().flat_map(|s| s.to_le_bytes()).collect();
    let n = match a.slot_tables.iter().position(|d| *d == bytes) {
        Some(n) => n,
        None => {
            a.slot_tables.push(bytes);
            a.slot_tables.len() - 1
        }
    };
    let (none, done) = (a.fresh(), a.fresh());
    load_byte(a, index, 0);
    a.op(format!("cp {}", g.slots.len()));
    a.op(format!("jr nc, {none}"));
    a.op("ld c, a");
    a.op("ld b, 0");
    a.op(format!("ld hl, K2Slots{n}"));
    a.op("add hl, bc");
    a.op("add hl, bc");
    a.op("ld a, [hl+]");
    a.op("ld h, [hl]");
    a.op("ld l, a");
    a.op("ld a, [hl]");
    a.op("and a");
    a.op(format!("jr z, {none}"));
    a.op("and $C0");
    a.op(format!("jr nz, {none}"));
    a.op("ld a, l");
    store(a, dst, 0);
    a.op("ld a, h");
    store(a, dst, 1);
    a.op(format!("jr {done}"));
    a.label(none);
    a.op("xor a");
    store(a, dst, 0);
    store(a, dst, 1);
    a.label(done);
    Ok(())
}

/// `A` into byte `i` of `dst`, a temporary or an absolute place, leaving
/// `HL` alone.
fn store(a: &mut Asm, dst: &Operand, i: u16) {
    match dst {
        Operand::Tmp { index, .. } => a.op(format!("ldh [hT0 + {}], a", u16::from(*index) + i)),
        Operand::Abs { address, .. } => a.op(format!("ld [{}], a", crate::asm::hex(address + i))),
        _ => unreachable!("checked by slot_of"),
    }
}
