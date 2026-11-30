//! The `forward` pass: within each block, a value copied into a place is
//! read from where it came from while both are unchanged, and a `rarg`
//! read through a pointer an `Addr` just stored reads the place itself;
//! then live.rs removes the stores no read needs and computes values
//! straight into the places they were copied to. Run to a fixed point,
//! a few rounds at most.
//!
//! A read is replaced only by one no dearer on the backend's rows
//! ([`rank`]: a constant, a temporary in HRAM, an absolute address, a
//! base-relative field, a pointer's target), and by a constant only where
//! the backend takes one ([`ops::Slot`]). What may have changed a place is
//! read off the op: a write to it, a write through any pointer or to any
//! state (which may reach a field or a `var`, never a temporary or a
//! private frame), or a call, an `emit` or a change of base, after which
//! nothing is assumed.

use ldh_ir::lir::{Block, Op, Operand, Program};
use ldh_tables::Scalar;

use crate::live;
use crate::ops::{self, Effect, Private, memory, overlap};

/// The most rounds of forwarding and cleaning a unit gets.
const ROUNDS: usize = 6;

/// Each unit cleaned callers first, so a routine's frame bytes live at its
/// `return` are those some call of it reads after it returns (its `ret`,
/// where a caller reads it), not the whole frame.
pub(crate) fn run(p: &mut Program) {
    let private = Private::of(p);
    // Cleaning only removes reads, so what each routine reads at its entry,
    // found once here, stays true of it.
    let calls = live::Calls::of(p, &private);
    let mut exits = vec![live::Live::new(); p.routines.len()];
    let none = live::Live::new();
    for s in &mut p.scripts {
        unit(&mut s.blocks, &none, &private, &calls);
        live::call_exits(&s.blocks, &none, &private, &calls, &mut exits);
    }
    for r in crate::inline::callee_first(p).into_iter().rev() {
        let exit = std::mem::take(&mut exits[r]);
        unit(&mut p.routines[r].blocks, &exit, &private, &calls);
        live::call_exits(&p.routines[r].blocks, &exit, &private, &calls, &mut exits);
    }
}

fn unit(blocks: &mut [Block], exit: &live::Live, private: &Private, calls: &live::Calls) {
    for _ in 0..ROUNDS {
        let mut changed = false;
        for b in blocks.iter_mut() {
            changed |= propagate(b, private);
        }
        changed |= live::clean(blocks, exit, private, calls);
        changed |= live::truthy_only(blocks, exit, private, calls);
        if !changed {
            break;
        }
    }
}

/// What the block's code so far says: `dst` holds `src`'s value; the
/// pointer at `ptr` holds `place`'s address.
#[derive(Default)]
pub(crate) struct Facts {
    copies: Vec<(Operand, Operand)>,
    addrs: Vec<(u16, Operand)>,
}

/// How dear a read of the operand is on the backend's rows, cheapest 0.
pub(crate) fn rank(o: &Operand) -> u8 {
    match o {
        Operand::Imm { .. } => 0,
        Operand::Tmp { .. } => 1,
        Operand::Abs { .. } => 2,
        Operand::Base { .. } | Operand::Saved { .. } | Operand::Other { .. } => 3,
        Operand::Ind { .. } => 4,
        Operand::Single { .. } => 5,
    }
}

/// `place` + `offset`, read as `ty`: a field of the place's record.
pub(crate) fn shifted(place: &Operand, offset: u16, ty: Scalar) -> Option<Operand> {
    Some(match *place {
        Operand::Abs { address, .. } => Operand::Abs {
            address: address.checked_add(offset)?,
            ty,
        },
        Operand::Base { offset: o, .. } => Operand::Base {
            offset: o.checked_add(offset)?,
            ty,
        },
        Operand::Saved { offset: o, .. } => Operand::Saved {
            offset: o.checked_add(offset)?,
            ty,
        },
        Operand::Other { offset: o, .. } => Operand::Other {
            offset: o.checked_add(offset)?,
            ty,
        },
        Operand::Ind { ptr, offset: o, .. } => Operand::Ind {
            ptr,
            offset: o.checked_add(offset)?,
            ty,
        },
        _ => return None,
    })
}

fn ptr_place(ptr: u16) -> Operand {
    Operand::Abs {
        address: ptr,
        ty: Scalar::U16,
    }
}

/// Whether `o`'s value or address could change when `w` is written.
fn touched_by(o: &Operand, w: &Operand, private: &Private) -> bool {
    if overlap(o, w) {
        return true;
    }
    if let Operand::Ind { ptr, .. } = o
        && (overlap(&ptr_place(*ptr), w)
            || (aliasing(w, private) && memory(&ptr_place(*ptr), private)))
    {
        return true;
    }
    // A write whose place is not known exactly may reach any state.
    (aliasing(w, private) && memory(o, private)) || (memory(w, private) && aliasing(o, private))
}

/// Whether `o` is a place whose bytes are not known exactly.
fn aliasing(o: &Operand, private: &Private) -> bool {
    memory(o, private) && !matches!(o, Operand::Abs { .. })
}

impl Facts {
    pub(crate) fn value_of(&self, o: &Operand) -> Option<&Operand> {
        self.copies.iter().find(|(d, _)| d == o).map(|(_, s)| s)
    }

    pub(crate) fn place_at(&self, ptr: u16) -> Option<&Operand> {
        self.addrs.iter().find(|(p, _)| *p == ptr).map(|(_, x)| x)
    }

    fn written(&mut self, w: &Operand, private: &Private) {
        self.copies
            .retain(|(d, s)| !touched_by(d, w, private) && !touched_by(s, w, private));
        // A place's address changes only with a pointer it is read through.
        self.addrs.retain(|(p, x)| {
            !touched_by(&ptr_place(*p), w, private)
                && !matches!(x, Operand::Ind { ptr, .. } if touched_by(&ptr_place(*ptr), w, private))
        });
    }

    /// Any state may have changed: a field, a `var`, a slot, a record.
    fn state_changed(&mut self, private: &Private) {
        self.copies.retain(|(d, s)| {
            !memory(d, private)
                && !memory(s, private)
                && !via_state(d, private)
                && !via_state(s, private)
        });
        self.addrs
            .retain(|(p, x)| !memory(&ptr_place(*p), private) && !via_state(x, private));
    }
}

impl Facts {
    /// What `op` leaves true after it runs, given what was true before.
    pub(crate) fn advance(&mut self, op: &Op, private: &Private) {
        match ops::effect(op) {
            Effect::Barrier => *self = Facts::default(),
            Effect::State => self.state_changed(private),
            Effect::None => {}
        }
        for w in ops::writes(op) {
            self.written(&w, private);
        }
        match op {
            Op::Copy { dst, src }
                if matches!(dst, Operand::Tmp { .. } | Operand::Abs { .. })
                    && !overlap(dst, src)
                    && !matches!(src, Operand::Single { .. }) =>
            {
                self.copies.push((dst.clone(), src.clone()));
            }
            Op::Addr { dst, of } if !matches!(of, Operand::Imm { .. } | Operand::Tmp { .. }) => {
                self.addrs.push((*dst, of.clone()));
            }
            _ => {}
        }
    }
}

/// Whether `o` reads its address through a pointer kept in state.
fn via_state(o: &Operand, private: &Private) -> bool {
    matches!(o, Operand::Ind { ptr, .. } if memory(&ptr_place(*ptr), private))
}

/// The block rewritten by its own facts; whether it changed.
fn propagate(b: &mut Block, private: &Private) -> bool {
    let mut facts = Facts::default();
    let mut changed = false;
    let mut dead = Vec::new();
    for (i, op) in b.ops.iter_mut().enumerate() {
        let before = op.clone();
        ops::early_mut(op, &mut |o| forward_address(o, &facts));
        ops::reads_mut(op, &mut |o, slot| replace(o, slot, &facts));
        if *op != before && reads_across_a_write(op) {
            *op = before.clone();
        }
        if let Op::Copy { dst, src } = op
            && dst == src
        {
            dead.push(i);
        }
        changed |= *op != before;
        facts.advance(op, private);
    }
    let before = b.term.clone();
    ops::term_all_mut(&mut b.term, &mut |o| forward_address(o, &facts));
    ops::term_reads_mut(&mut b.term, &mut |o, slot| replace(o, slot, &facts));
    changed |= b.term != before;
    for i in dead.into_iter().rev() {
        b.ops.remove(i);
        changed = true;
    }
    changed
}

/// Whether `op` reads a place overlapping one it writes that starts at
/// another byte: the ROM goes byte by byte, so it would read bytes it had
/// already written.
fn reads_across_a_write(op: &Op) -> bool {
    let writes = ops::writes(op);
    ops::reads(op)
        .into_iter()
        .any(|r| writes.iter().any(|w| overlap(r, w) && !same_start(r, w)))
}

fn same_start(a: &Operand, b: &Operand) -> bool {
    match (a, b) {
        (Operand::Tmp { index: x, .. }, Operand::Tmp { index: y, .. }) => x == y,
        (Operand::Abs { address: x, .. }, Operand::Abs { address: y, .. }) => x == y,
        _ => false,
    }
}

pub(crate) fn forward_address(o: &mut Operand, facts: &Facts) {
    if let Operand::Ind { ptr, offset, ty } = *o
        && let Some(place) = facts.place_at(ptr)
        && let Some(at) = shifted(place, offset, ty)
    {
        *o = at;
    }
}

pub(crate) fn replace(o: &mut Operand, slot: ops::Slot, facts: &Facts) {
    if let Some(s) = facts.value_of(o)
        && rank(s) <= rank(o)
        && (!matches!(s, Operand::Imm { .. }) || slot == ops::Slot::Source)
    {
        *o = s.clone();
    }
}
