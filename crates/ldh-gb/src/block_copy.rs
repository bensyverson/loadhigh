//! `CopyTable` (patterns.md Errata 466): a constant table's bytes into work
//! RAM in one loop. `HL` = the source, `DE` = the destination (§1's base,
//! pushed around it), `BC` = the count. An unbanked game loops in line, 8
//! bytes of code and 10 M-cycles a byte; a banked game's code runs in the
//! switchable bank, so it calls farcopy.asm's `FarCopy` in ROM0, which maps
//! the table's bank once.

use ldh_ir::lir::{Op, Operand, Program};

use crate::EmitError;
use crate::asm::{Asm, hex};
use crate::code::load_byte;

/// farcopy.asm, embedded in a banked program that copies a block.
pub(crate) const FARCOPY: &str = include_str!("farcopy.asm");

/// Whether the program copies a block of a constant table.
pub(crate) fn any(p: &Program) -> bool {
    p.scripts
        .iter()
        .flat_map(|s| &s.blocks)
        .chain(p.routines.iter().flat_map(|r| &r.blocks))
        .flat_map(|b| &b.ops)
        .any(|op| matches!(op, Op::CopyTable { .. }))
}

/// The count in `BC` that `dec c` / `jr nz` / `dec b` / `jr nz` ends after
/// `bytes` passes.
fn counter(bytes: u16) -> u16 {
    bytes.wrapping_add(0xFF) & 0xFF00 | bytes & 0xFF
}

/// The bytes [`counter`] counts.
pub(crate) fn bytes_of(counter: u16) -> u16 {
    let (outer, inner) = (counter >> 8, counter & 0xFF);
    let first = if inner == 0 { 256 } else { inner };
    outer.saturating_sub(1) * 256 + first
}

/// Loads of an address or an offset move through `A` alone.
fn direct(o: &Operand) -> Result<(), EmitError> {
    match o {
        Operand::Imm { .. } | Operand::Tmp { .. } | Operand::Abs { .. } => Ok(()),
        _ => Err(EmitError::Lir(format!("a block copy's address in {o:?}"))),
    }
}

/// `bytes` bytes of `Table<table>` from byte `from` to the address `to`.
pub(crate) fn copy(
    a: &mut Asm,
    table: usize,
    from: &Operand,
    to: &Operand,
    bytes: u16,
) -> Result<(), EmitError> {
    direct(from)?;
    direct(to)?;
    if bytes == 0 {
        return Err(EmitError::Lir("a block copy of no bytes".into()));
    }
    match from {
        Operand::Imm { value, .. } => a.op(format!("ld hl, Table{table} + {value}")),
        from => {
            load_byte(a, from, 0);
            a.op("ld l, a");
            load_byte(a, from, 1);
            a.op("ld h, a");
            a.op(format!("ld bc, Table{table}"));
            a.op("add hl, bc");
        }
    }
    a.op("push de");
    match to {
        Operand::Imm { value, .. } => a.op(format!("ld de, {}", hex(*value as u16))),
        to => {
            load_byte(a, to, 0);
            a.op("ld e, a");
            load_byte(a, to, 1);
            a.op("ld d, a");
        }
    }
    a.op(format!("ld bc, {}", hex(counter(bytes))));
    if a.bank.banked() {
        a.op(format!("ld a, BANK(Table{table})"));
        a.op("call FarCopy");
    } else {
        let top = a.fresh();
        a.label(&top);
        a.op("ld a, [hl+]");
        a.op("ld [de], a");
        a.op("inc de");
        a.op("dec c");
        a.op(format!("jr nz, {top}"));
        a.op("dec b");
        a.op(format!("jr nz, {top}"));
    }
    a.op("pop de");
    Ok(())
}
