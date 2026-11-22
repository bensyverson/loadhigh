//! Which pointers may hold the address of a value lying across a
//! 256-byte page (patterns.md Errata 172, 221 and 418), so ldh-gb steps
//! through them with 16-bit sums.

use ldh_ir::lir::{Op, Operand};
use ldh_tables::Scalar;

use crate::composite::size;
use crate::frames::{Frame, Param};
use crate::statics::Slot;

/// The extents of the values placement may let cross a page: each `var`,
/// each slot of a frame (a parameter's copy or scratch slot, a local, a
/// task's, a `fn`'s value), and a walk's script snapshot
/// ([`crate::statics::place_whole`]). A pool slot, a ROM record and a ring
/// are placed to fit one (06 ▸ Frames, Revision 1305).
fn regions(statics: &crate::statics::Statics) -> Vec<(u16, u16)> {
    let slot = |s: &Slot| (s.offset, size(&s.leaves));
    let frame = |f: &Frame, out: &mut Vec<(u16, u16)>| {
        for p in &f.params {
            match p {
                Param::Value(s) => out.push(slot(s)),
                Param::Ptr {
                    scratch: Some(s), ..
                } => out.push(slot(s)),
                Param::Ptr { .. } => {}
            }
        }
        out.extend(f.locals.iter().flatten().map(slot));
        out.extend(f.ret.iter().map(slot));
    };
    let mut out: Vec<(u16, u16)> = statics.vars.values().map(slot).collect();
    for f in statics.frames.iter().flatten() {
        frame(f, &mut out);
    }
    for f in statics.task_frames.values().flatten() {
        frame(f, &mut out);
    }
    out.extend(statics.snapshots.values().map(slot));
    out.retain(|&(at, n)| n > 1 && at / 256 != (at + n - 1) / 256);
    // Placement never overlaps two items, so a sorted list answers
    // "inside" by binary search however many slots a program's frames have.
    out.sort_unstable();
    out
}

/// The pointers that may hold the address of a value lying across a
/// 256-byte page ([`ldh_ir::lir::Program::crossing`]; patterns.md Errata
/// 172): one written with the address of a place inside a value that
/// crosses a page (an `Addr` of it, or a sum or copy from its address as a
/// constant: a cursor's start), or from a pointer that may, found until
/// nothing changes. A cursor pointed at a constant table (`TableAddr`)
/// always may: the linker does not align a table, so a record of it may lie
/// across a page whatever its size. Any other pointer points at a pool slot
/// or a ROM record, which never cross one.
pub(crate) fn crossing(p: &ldh_ir::lir::Program, statics: &crate::statics::Statics) -> Vec<u16> {
    use std::collections::BTreeSet;
    let regions = regions(statics);
    let inside = |a: i64| {
        // The regions are sorted and disjoint: the one that could hold `a`
        // is the last that starts at or below it.
        let i = regions.partition_point(|&(at, _)| i64::from(at) <= a);
        i > 0 && {
            let (at, n) = regions[i - 1];
            a < i64::from(at) + i64::from(n)
        }
    };
    // A pointer word, or a `u16` temporary of one script or routine (an
    // `&` argument's address taken early, scratch_args.rs ▸ address_store),
    // whatever else that temporary holds elsewhere in it.
    #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
    enum Holder {
        Word(u16),
        Tmp(usize, u8),
    }
    let mut set = BTreeSet::new();
    let codes: Vec<Vec<&ldh_ir::lir::Block>> = p
        .scripts
        .iter()
        .map(|s| s.blocks.iter().collect())
        .chain(p.routines.iter().map(|r| r.blocks.iter().collect()))
        .collect();
    loop {
        let before = set.len();
        let held = |o: &Operand, code: usize| match *o {
            Operand::Abs {
                address,
                ty: Scalar::U16,
            } => Some(Holder::Word(address)),
            Operand::Tmp {
                index,
                ty: Scalar::U16,
            } => Some(Holder::Tmp(code, index)),
            _ => None,
        };
        let from = |o: &Operand, code: usize, set: &BTreeSet<Holder>| match *o {
            Operand::Imm { value, .. } => inside(value),
            _ => held(o, code).is_some_and(|h| set.contains(&h)),
        };
        for (code, blocks) in codes.iter().enumerate() {
            for op in blocks.iter().flat_map(|b| &b.ops) {
                let found = match op {
                    Op::Addr { dst, of } => {
                        let hit = match *of {
                            Operand::Abs { address, .. } => inside(i64::from(address)),
                            Operand::Ind { ptr, .. } => set.contains(&Holder::Word(ptr)),
                            _ => false,
                        };
                        hit.then_some(Holder::Word(*dst))
                    }
                    Op::TableAddr { dst, .. } => Some(Holder::Word(*dst)),
                    Op::Bin { dst, a, b, .. } if from(a, code, &set) || from(b, code, &set) => {
                        held(dst, code)
                    }
                    // A cast of a listed pointer is listed too (review
                    // rv239): no lowering casts an address today, and
                    // ldh-opt's privacy analysis already takes a cast as
                    // exposing one, so the two stay in step if one does.
                    Op::Copy { dst, src } | Op::Cast { dst, src } if from(src, code, &set) => {
                        held(dst, code)
                    }
                    _ => None,
                };
                if let Some(d) = found {
                    set.insert(d);
                }
            }
        }
        if set.len() == before {
            return set
                .into_iter()
                .filter_map(|h| match h {
                    Holder::Word(w) => Some(w),
                    Holder::Tmp(..) => None,
                })
                .collect();
        }
    }
}
