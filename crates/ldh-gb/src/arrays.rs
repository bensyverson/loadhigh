//! Patterns.md Errata 46: an array's element at a computed index. `HL` =
//! the array's first byte + index × the element's width (the index one
//! byte, so the sum is `add hl, bc`), then the element's bytes through
//! `[hl+]`, the other operand moving through `A` alone (LIR keeps it a
//! `Tmp`, an `Abs` or a constant), so no row here needs `HL` twice.
//! Constant arrays are tables in ROM, `Table<n>`.

use ldh_ir::lir::{ArrayAt, Operand, Program};

use crate::EmitError;
use crate::asm::{Asm, hex};
use crate::code::{load_byte, store_byte, width};

/// Whether an operand's bytes move through `A` alone.
fn direct(o: &Operand) -> bool {
    matches!(
        o,
        Operand::Tmp { .. } | Operand::Abs { .. } | Operand::Imm { .. }
    )
}

/// `HL` = element `index` of the array at `base`, `w` bytes each.
fn element(a: &mut Asm, base: &str, index: &Operand, w: u16) {
    load_byte(a, index, 0);
    a.op("ld l, a");
    a.op("ld h, 0");
    // Elements are 1, 2 or 4 bytes (scalars), so the offset is a shift
    // (review rv132 F1: this doubled `w - 1` times, eight bytes a `u32`).
    debug_assert!(w.is_power_of_two());
    for _ in 0..w.trailing_zeros() {
        a.op("add hl, hl");
    }
    a.op(format!("ld bc, {base}"));
    a.op("add hl, bc");
}

fn base(array: ArrayAt) -> String {
    match array {
        ArrayAt::Ram(at) => hex(at),
        ArrayAt::Rom(n) => format!("Table{n}"),
    }
}

/// `dst = array[index]`.
pub(crate) fn load(
    a: &mut Asm,
    dst: &Operand,
    array: ArrayAt,
    index: &Operand,
) -> Result<(), EmitError> {
    if !direct(dst) {
        return Err(EmitError::Lir(format!("a LoadAt into {dst:?}")));
    }
    let w = width(dst);
    element(a, &base(array), index, w);
    for i in 0..w {
        a.op(if i + 1 < w {
            "ld a, [hl+]"
        } else {
            "ld a, [hl]"
        });
        store_byte(a, dst, i)?;
    }
    Ok(())
}

/// `array[index] = src`.
pub(crate) fn store(
    a: &mut Asm,
    array: u16,
    index: &Operand,
    src: &Operand,
) -> Result<(), EmitError> {
    if !direct(src) {
        return Err(EmitError::Lir(format!("a StoreAt from {src:?}")));
    }
    let w = width(src);
    element(a, &hex(array), index, w);
    for i in 0..w {
        load_byte(a, src, i);
        a.op(if i + 1 < w {
            "ld [hl+], a"
        } else {
            "ld [hl], a"
        });
    }
    Ok(())
}

/// The constant arrays, each `Table<n>`, in ROM0.
pub(crate) fn data(a: &mut Asm, p: &Program, file: &str) {
    if p.tables.is_empty() {
        return;
    }
    a.section(file, 1, "constant arrays", "ROM0");
    for (n, t) in p.tables.iter().enumerate() {
        a.label(format!("Table{n}"));
        for chunk in t.chunks(16) {
            let list: Vec<String> = chunk.iter().map(|b| format!("${b:02X}")).collect();
            a.op(format!("db {}", list.join(", ")));
        }
    }
}
