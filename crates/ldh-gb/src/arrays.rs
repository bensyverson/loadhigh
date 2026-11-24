//! Patterns.md Errata 46: an array's element at a computed index. `HL` =
//! the array's first byte + index × the element's width (the index one
//! byte, so the sum is `add hl, bc`; Errata 120 for a `px`'s 3 bytes),
//! then the element's bytes through `[hl+]`, the other operand moving
//! through `A` alone (LIR keeps it a `Tmp`, an `Abs` or a constant), so
//! no row here needs `HL` twice.
//! Constant arrays are tables in ROM, `Table<n>`.

use std::collections::BTreeSet;

use ldh_ir::lir::{ArrayAt, DescPiece, ElemAt, ElemBase, Op, Operand, Program};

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
    if width(index) == 2 {
        // A `u16` index (a table past 256 rows): the high byte waits in
        // `B`, which only a load through `HL` cannot touch.
        load_byte(a, index, 1);
        a.op("ld b, a");
        load_byte(a, index, 0);
        a.op("ld l, a");
        a.op("ld h, b");
    } else {
        load_byte(a, index, 0);
        a.op("ld l, a");
        a.op("ld h, 0");
    }
    // index × w by its bits, high to low: a shift for 1, 2 or 4 bytes
    // (review rv132 F1: this doubled `w - 1` times, eight bytes a `u32`),
    // and for a `px`'s 3, index × 2 + index (review rv160 S2: a shift
    // alone took 3 as 1).
    if !w.is_power_of_two() {
        a.op("ld c, l");
        a.op("ld b, h");
    }
    for bit in (0..15 - w.leading_zeros()).rev() {
        a.op("add hl, hl");
        if w & (1 << bit) != 0 {
            a.op("add hl, bc");
        }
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
    if let (ArrayAt::Rom(n), true) = (array, a.bank.banked()) {
        // A banked program's table may be in any bank: FarRead switches
        // it in around the read (patterns.md Errata 101).
        a.op(format!("ld a, BANK(Table{n})"));
        a.op(format!("ld b, {w}"));
        a.op("call FarRead");
        for i in 0..w {
            a.op(format!("ldh a, [hFar + {i}]"));
            store_byte(a, dst, i)?;
        }
        return Ok(());
    }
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

/// The tables some code reads through a cursor (`TableAddr`; patterns.md
/// Errata 240): its reads are plain loads, with no bank switched in, so
/// such a table stays in ROM0.
pub(crate) fn cursor_tables(p: &Program) -> BTreeSet<usize> {
    p.scripts
        .iter()
        .flat_map(|s| &s.blocks)
        .chain(p.routines.iter().flat_map(|r| &r.blocks))
        .flat_map(|b| &b.ops)
        .filter_map(|op| match op {
            Op::TableAddr { table, .. } => Some(*table),
            _ => None,
        })
        // A stored text's element hole reads its table when shown, from
        // any bank (textstore.asm's piece 13).
        .chain(p.text_descs.iter().flatten().filter_map(|d| match d {
            DescPiece::Elem {
                at:
                    ElemAt {
                        base: ElemBase::Table(n),
                        ..
                    },
                ..
            } => Some(*n),
            _ => None,
        }))
        .collect()
}

/// The constant arrays, each `Table<n>`, in ROM0; in a banked program,
/// each in a section of its own, which the plan places (banks.rs), but
/// for one read through a cursor, which stays in ROM0.
pub(crate) fn data(a: &mut Asm, p: &Program, file: &str) {
    if p.tables.is_empty() {
        return;
    }
    if !a.bank.banked() {
        a.section(file, 1, "constant arrays", "ROM0");
    }
    let fixed = cursor_tables(p);
    for (n, t) in p.tables.iter().enumerate() {
        if a.bank.banked() {
            let owner = format!("table {n}");
            if fixed.contains(&n) {
                a.section(file, 1, &owner, "ROM0");
            } else {
                a.unit_section((file, 1, &owner), "ROM0", crate::banks::Unit::Table(n));
            }
        }
        a.label(format!("Table{n}"));
        for chunk in t.chunks(16) {
            let list: Vec<String> = chunk.iter().map(|b| format!("${b:02X}")).collect();
            a.op(format!("db {}", list.join(", ")));
        }
    }
}
