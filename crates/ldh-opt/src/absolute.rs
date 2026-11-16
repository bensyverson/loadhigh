//! Absolute addressing for owners at a fixed address, one of the
//! research's compiler-only candidates (rulings ▸ Ninety-second round 9;
//! project/2026-11-15-gb-optimizations-research.md, item 3): a script's
//! base is its owner's record, which for a scene is the scene record and
//! for a kind with one slot in every group that holds it is that slot,
//! one address however the script is reached. A field at the base is then
//! that absolute place, read and written without the base's prologue, and
//! an `Addr` of it is a pointer to one fixed place, which specialization
//! can follow through the calls it is passed to.
//!
//! A script that walks a pool (`for`) moves its base to each item, so its
//! fields stay base-relative; so do routines, whose base is their
//! callers'.

use ldh_ir::lir::{Op, Operand, Program, Script, ScriptOwner, Term};

use crate::ops;

pub(crate) fn run(p: &mut Program) -> bool {
    let mut changed = false;
    for s in 0..p.scripts.len() {
        let Some(base) = fixed_base(p, &p.scripts[s]) else {
            continue;
        };
        for b in &mut p.scripts[s].blocks {
            let mut at = |o: &mut Operand| {
                if let Operand::Base { offset, ty } = *o
                    && let Some(address) = base.checked_add(offset)
                {
                    *o = Operand::Abs { address, ty };
                    changed = true;
                }
            };
            for op in &mut b.ops {
                ops::all_mut(op, &mut at);
            }
            ops::term_all_mut(&mut b.term, &mut at);
        }
    }
    changed
}

/// The one address script `s`'s base always holds, when it has one.
fn fixed_base(p: &Program, s: &Script) -> Option<u16> {
    let walks = s.blocks.iter().any(|b| {
        matches!(b.term, Term::ForPool { .. } | Term::ForNext { .. })
            || b.ops.iter().any(|op| matches!(op, Op::LeaveFor))
    });
    if walks {
        return None;
    }
    match s.owner {
        ScriptOwner::Scene(sc) => p.scenes.get(sc).map(|scene| scene.record),
        ScriptOwner::Kind(k) => {
            let mut slots = p
                .groups
                .iter()
                .filter(|g| g.kind == k)
                .flat_map(|g| g.slots.iter().copied());
            let first = slots.next()?;
            slots.all(|a| a == first).then_some(first)
        }
    }
}
