//! 06's pass 2, compile-time specialization (S7's Lever 1): a value the
//! whole program passes as one constant ([`Known`]) is read as that
//! constant. A map handle every call passes the same is a constant
//! `props_at`'s row can fold its descriptor into, and the fields of the
//! one top-level `let` record every call passes (`HERO_BODY`) are
//! constants in place of reads through its pointer.
//!
//! Every caller of the platformer's routines agrees, so no routine needs
//! a copy specialized per call: the copy is the routine itself. A value
//! that differs between calls stays a read.
//!
//! A constant goes only where the backend takes one ([`ops::Slot`]); an
//! `Addr` of a place in a known record becomes that record's bytes from
//! there (`AddrData`), so what reads through it is known too; and a place
//! read or written through a pointer that always points at one absolute
//! place is that place. Pass 5, constant folding, reads the same facts to
//! fold what a constant cannot stand in for.

use ldh_ir::lir::{Block, Op, Operand, Program};

use crate::known::{Known, Target};
use crate::ops::{self, Private};

pub(crate) fn run(p: &mut Program) -> bool {
    let private = Private::of(p);
    let known = Known::of(p, &private);
    let mut changed = false;
    for s in &mut p.scripts {
        changed |= unit(&mut s.blocks, &known);
    }
    for r in &mut p.routines {
        changed |= unit(&mut r.blocks, &known);
    }
    changed
}

fn unit(blocks: &mut [Block], known: &Known) -> bool {
    let mut changed = false;
    for b in blocks {
        for op in &mut b.ops {
            let before = op.clone();
            if let Op::Addr {
                dst,
                of: Operand::Ind { ptr, offset, .. },
            } = *op
                && let Some(Target::Data(d, at)) = known.target(ptr)
                && let Some(bytes) = at
                    .checked_add(offset)
                    .and_then(|from| d.get(usize::from(from)..))
                    .filter(|b| !b.is_empty())
            {
                *op = Op::AddrData {
                    dst,
                    bytes: bytes.to_vec(),
                };
            }
            ops::reads_mut(op, &mut |o, slot| constant(o, slot, known));
            ops::early_mut(op, &mut |o| place(o, known));
            changed |= *op != before;
        }
        let before = b.term.clone();
        ops::term_reads_mut(&mut b.term, &mut |o, slot| constant(o, slot, known));
        ops::term_all_mut(&mut b.term, &mut |o| place(o, known));
        changed |= b.term != before;
    }
    changed
}

/// A place through a pointer that always points at one absolute place,
/// as that place.
fn place(o: &mut Operand, known: &Known) {
    if let Operand::Ind { ptr, offset, ty } = *o
        && let Some(Target::Place(a)) = known.target(ptr)
        && let Some(address) = a.checked_add(offset)
    {
        *o = Operand::Abs { address, ty };
    }
}

fn constant(o: &mut Operand, slot: ops::Slot, known: &Known) {
    if slot == ops::Slot::Source
        && let Some(value) = known.value(o)
    {
        *o = Operand::Imm { value, ty: o.ty() };
    }
}
