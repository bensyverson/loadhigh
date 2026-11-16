//! What the whole program says a private frame byte always holds: the
//! analysis behind 06's pass 2, compile-time specialization.
//!
//! A byte of a private frame ([`Private`]) is written only by the ops
//! that name it (no `Addr` reaches it, no array or ring lies in it), and
//! every read of it follows a write in the same activation (a call's
//! arguments are stored before it, a local before its read; the premise
//! live.rs's liveness rests on too). So when every op in the program that
//! writes the byte writes one value, every read of it sees that value: a
//! map handle every caller passes as the same constant, or a field of the
//! one top-level `let` record every caller passes. The same holds for a
//! `rarg` pointer every write of which points at one place: into one ROM
//! record (`AddrData`, or an `Addr` of a place read through such a
//! pointer), whose bytes a read through it is; or at one absolute place
//! (an `inout` local every call passes), which a read or write through
//! it is.
//!
//! The facts are found from none upward, each from facts found before it,
//! so a value passed down a chain of calls (the script's constant to
//! `step`'s frame, `step`'s to `touch`'s, `touch`'s to `touch_row`'s) is
//! found link by link; a cycle of copies stays unknown.

use std::collections::BTreeMap;

use ldh_ir::lir::{Block, Op, Operand, Program};

use crate::ops::{self, Private};

/// Where a byte written into a private frame comes from.
#[derive(Clone, Debug, PartialEq)]
enum From {
    /// A constant's byte.
    Byte(u8),
    /// Another place's byte (an absolute address).
    At(u16),
    /// Byte `index` of the record a pointer at `ptr` points into.
    Through { ptr: u16, index: u16 },
    /// A pointer's low or high byte, written whole at the pointer `ptr`.
    Pointer(u16),
    /// Anything else: an op that computes it.
    Other,
}

/// Where a pointer written into a private frame points.
#[derive(Clone, Debug, PartialEq)]
enum Points {
    /// A known target.
    At(Target),
    /// Where the pointer at `ptr` points, plus `offset`.
    Via { ptr: u16, offset: u16 },
    /// A place whose address the LIR does not fix.
    Other,
}

/// What a known pointer points at.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Target {
    /// A ROM record's bytes, from `at`.
    Data(Vec<u8>, u16),
    /// The place at this absolute address.
    Place(u16),
}

impl Target {
    fn plus(&self, offset: u16) -> Option<Target> {
        Some(match self {
            Target::Data(d, at) => Target::Data(d.clone(), at.checked_add(offset)?),
            Target::Place(a) => Target::Place(a.checked_add(offset)?),
        })
    }
}

/// The bytes and pointers every write agrees on.
#[derive(Clone, Debug, Default)]
pub(crate) struct Known {
    bytes: BTreeMap<u16, u8>,
    /// By the pointer's first byte: what it points at.
    ptrs: BTreeMap<u16, Target>,
}

impl Known {
    pub(crate) fn of(p: &Program, private: &Private) -> Known {
        let mut writes: BTreeMap<u16, Vec<From>> = BTreeMap::new();
        let mut pointers: BTreeMap<u16, Vec<Points>> = BTreeMap::new();
        let units = p
            .scripts
            .iter()
            .map(|s| &s.blocks)
            .chain(p.routines.iter().map(|r| &r.blocks));
        for blocks in units {
            collect(blocks, private, &mut writes, &mut pointers);
        }
        let mut k = Known::default();
        loop {
            let mut changed = false;
            for (&x, list) in &writes {
                if k.bytes.contains_key(&x) {
                    continue;
                }
                if let Some(v) = agreed(list.iter().map(|f| k.byte_from(f))) {
                    k.bytes.insert(x, v);
                    changed = true;
                }
            }
            for (&ptr, list) in &pointers {
                if k.ptrs.contains_key(&ptr) || !whole_pointer(&writes, ptr) {
                    continue;
                }
                if let Some(v) = agreed(list.iter().map(|w| k.points(w))) {
                    k.ptrs.insert(ptr, v);
                    changed = true;
                }
            }
            if !changed {
                return k;
            }
        }
    }

    fn byte_from(&self, f: &From) -> Option<u8> {
        match *f {
            From::Byte(v) => Some(v),
            From::At(a) => self.bytes.get(&a).copied(),
            From::Through { ptr, index } => self.record_byte(ptr, index),
            From::Pointer(_) | From::Other => None,
        }
    }

    fn points(&self, w: &Points) -> Option<Target> {
        match w {
            Points::At(t) => Some(t.clone()),
            Points::Via { ptr, offset } => self.ptrs.get(ptr)?.plus(*offset),
            Points::Other => None,
        }
    }

    /// Byte `index` of what the pointer at `ptr` points at, when known.
    fn record_byte(&self, ptr: u16, index: u16) -> Option<u8> {
        match self.ptrs.get(&ptr)? {
            Target::Data(d, at) => d.get(usize::from(at.checked_add(index)?)).copied(),
            Target::Place(a) => self.bytes.get(&a.checked_add(index)?).copied(),
        }
    }

    /// What the pointer at `ptr` always points at.
    pub(crate) fn target(&self, ptr: u16) -> Option<&Target> {
        self.ptrs.get(&ptr)
    }

    /// `o`'s value when every byte of it is known: an absolute place in a
    /// private frame, or a read through a known pointer.
    pub(crate) fn value(&self, o: &Operand) -> Option<i64> {
        let n = ops::width(o);
        let bytes: Option<Vec<u8>> = match *o {
            Operand::Abs { address, .. } => (0..n)
                .map(|i| self.bytes.get(&address.checked_add(i)?).copied())
                .collect(),
            Operand::Ind { ptr, offset, .. } => (0..n)
                .map(|i| self.record_byte(ptr, offset.checked_add(i)?))
                .collect(),
            _ => None,
        };
        o.ty().from_le_bytes(&bytes?)
    }
}

/// The one value every item gives, when each gives one.
fn agreed<T: PartialEq>(mut items: impl Iterator<Item = Option<T>>) -> Option<T> {
    let first = items.next()??;
    for v in items {
        if v? != first {
            return None;
        }
    }
    Some(first)
}

/// Whether the pointer at `ptr` is only ever written whole, as a pointer
/// at `ptr`.
fn whole_pointer(writes: &BTreeMap<u16, Vec<From>>, ptr: u16) -> bool {
    let only = |a: Option<u16>| {
        a.and_then(|a| writes.get(&a))
            .is_some_and(|l| l.iter().all(|f| *f == From::Pointer(ptr)))
    };
    only(Some(ptr)) && only(ptr.checked_add(1))
}

fn collect(
    blocks: &[Block],
    private: &Private,
    writes: &mut BTreeMap<u16, Vec<From>>,
    pointers: &mut BTreeMap<u16, Vec<Points>>,
) {
    for op in blocks.iter().flat_map(|b| &b.ops) {
        match op {
            Op::Addr { dst, of } => {
                let w = match *of {
                    Operand::Ind { ptr, offset, .. } => Points::Via { ptr, offset },
                    Operand::Abs { address, .. } => Points::At(Target::Place(address)),
                    _ => Points::Other,
                };
                pointer(*dst, w, private, writes, pointers);
                continue;
            }
            Op::AddrData { dst, bytes } => {
                let w = Points::At(Target::Data(bytes.clone(), 0));
                pointer(*dst, w, private, writes, pointers);
                continue;
            }
            _ => {}
        }
        for w in ops::writes(op) {
            let Operand::Abs { address, .. } = w else {
                continue;
            };
            for i in 0..ops::width(&w) {
                let Some(x) = address.checked_add(i) else {
                    continue;
                };
                if !private.contains(x) {
                    continue;
                }
                let from = match op {
                    Op::Copy { src, .. } => byte_of(src, i),
                    _ => From::Other,
                };
                writes.entry(x).or_default().push(from);
            }
        }
    }
}

fn pointer(
    dst: u16,
    w: Points,
    private: &Private,
    writes: &mut BTreeMap<u16, Vec<From>>,
    pointers: &mut BTreeMap<u16, Vec<Points>>,
) {
    for x in [Some(dst), dst.checked_add(1)].into_iter().flatten() {
        if private.contains(x) {
            writes.entry(x).or_default().push(From::Pointer(dst));
        }
    }
    pointers.entry(dst).or_default().push(w);
}

/// Where byte `i` of a copy's source comes from.
fn byte_of(src: &Operand, i: u16) -> From {
    match *src {
        Operand::Imm { value, ty } => ty
            .to_le_bytes(value)
            .get(usize::from(i))
            .map_or(From::Other, |b| From::Byte(*b)),
        Operand::Abs { address, .. } => address.checked_add(i).map_or(From::Other, From::At),
        Operand::Ind { ptr, offset, .. } => offset
            .checked_add(i)
            .map_or(From::Other, |index| From::Through { ptr, index }),
        _ => From::Other,
    }
}
