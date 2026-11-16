//! `ring<T, N>`'s push and pop (patterns.md Errata 37): each ring's
//! descriptor in ROM, and calls of rings.asm's routines.

use ldh_ir::lir::{Op, Operand, Program, Ring};

use crate::EmitError;
use crate::asm::{Asm, hex};
use crate::code::store_byte;

/// The ring routines' assembly, embedded in a program with rings.
pub(crate) const RINGS: &str = include_str!("rings.asm");

/// Every ring the program's code pushes or pops, once each.
fn rings(p: &Program) -> Vec<Ring> {
    let mut out: Vec<Ring> = Vec::new();
    let blocks = p
        .scripts
        .iter()
        .flat_map(|s| &s.blocks)
        .chain(p.routines.iter().flat_map(|r| &r.blocks));
    for op in blocks.flat_map(|b| &b.ops) {
        if let Op::RingPush { ring } | Op::RingPop { ring, .. } = op
            && !out.iter().any(|r| r.head == ring.head)
        {
            out.push(*ring);
        }
    }
    out
}

/// Whether the program has a ring.
pub(crate) fn any(p: &Program) -> bool {
    !rings(p).is_empty()
}

fn desc(r: &Ring) -> String {
    format!("RingDesc_{:04X}", r.head)
}

/// Each ring's descriptor: { dw header, dw items, db N, db S, dw buffer }.
pub(crate) fn data(a: &mut Asm, p: &Program, file: &str) -> Result<(), EmitError> {
    let rings = rings(p);
    if rings.is_empty() {
        return Ok(());
    }
    a.section(file, 1, "ring descriptors", "ROM0");
    for r in rings {
        if r.capacity == 0 || r.capacity > 128 || r.size == 0 {
            return Err(EmitError::Lir(format!("a ring of {} items", r.capacity)));
        }
        if (r.items & 0xFF) + u16::from(r.capacity) * u16::from(r.size) > 256 {
            return Err(EmitError::Lir("a ring's items across a page".into()));
        }
        a.label(format!("{}:", desc(&r)));
        a.op(format!("dw {}, {}", hex(r.head), hex(r.items)));
        a.op(format!("db {}, {}", r.capacity, r.size));
        a.op(format!("dw {}", hex(r.buf)));
    }
    Ok(())
}

/// `RingPush` of the item in the ring's buffer.
pub(crate) fn push(a: &mut Asm, r: &Ring) {
    a.op(format!("ld hl, {}", desc(r)));
    a.op("call RingPush");
}

/// `RingPop`, its answer into `ok`.
pub(crate) fn pop(a: &mut Asm, r: &Ring, ok: &Operand) -> Result<(), EmitError> {
    a.op(format!("ld hl, {}", desc(r)));
    a.op("call RingPop");
    store_byte(a, ok, 0)
}
