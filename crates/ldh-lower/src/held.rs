//! A script's array local that a computed index reaches (patterns.md Errata
//! 490). A temporary has no address to index from (it may lie in HRAM, in a
//! spill area, or be a constant), so such a local is kept in its owner's
//! record, as one live across a wait is (trail_frames.rs): each instance has
//! its own, so no `finally` run by a replacing spawn or a `kill` shares it.
//! Which locals these are only the lowering tells, so the pass that meets one
//! is thrown away and the program lowered again with its storage
//! (program.rs); a program that has none is laid out as before.

use std::cell::RefCell;

use ldh_ir::ast::{self, Name, Origin};
use ldh_ir::lir::{Operand, ScriptOwner};

use crate::code::Lower;

/// A local to keep in `owner`'s record.
#[derive(Clone, Debug)]
pub(crate) struct HeldLocal {
    pub owner: ScriptOwner,
    pub origin: Origin,
    pub ty: ast::Type,
}

impl HeldLocal {
    pub(crate) fn same_place(&self, other: &Self) -> bool {
        self.owner == other.owner && self.origin == other.origin
    }
}

thread_local! {
    /// The locals the pass found with no storage to index.
    static WANTED: RefCell<Vec<HeldLocal>> = const { RefCell::new(Vec::new()) };
}

/// The locals a pass found since the last call.
pub(crate) fn take_wanted() -> Vec<HeldLocal> {
    WANTED.with(|w| std::mem::take(&mut *w.borrow_mut()))
}

/// Where a stand-in's leaves are said to be, in a pass that is thrown away.
const STAND_IN: u16 = 0xC000;

impl Lower<'_> {
    /// `parts`, the leaves of the value `n` names, as a computed index can
    /// reach them. A local held in temporaries is asked for storage and
    /// stood in for, so the pass goes on to find the others. One asked for
    /// already and still in temporaries is left as it is, to be refused: no
    /// stand-in survives into a pass that is kept.
    pub(crate) fn indexable(
        &mut self,
        n: &Name,
        ty: &ast::Type,
        parts: Vec<Operand>,
    ) -> Vec<Operand> {
        let Name::Local(slot) = n else {
            return parts;
        };
        let held = parts
            .iter()
            .any(|p| matches!(p, Operand::Tmp { .. } | Operand::Imm { .. }));
        if !held || !self.keeps_locals || self.framed() {
            return parts;
        }
        let Some(&origin) = self.binder_origins.get(&slot.0) else {
            return parts;
        };
        let wanted = HeldLocal {
            owner: self.owner,
            origin,
            ty: ty.clone(),
        };
        if self.statics.held.iter().any(|h| h.same_place(&wanted)) {
            return parts;
        }
        WANTED.with(|w| w.borrow_mut().push(wanted));
        parts
            .iter()
            .scan(STAND_IN, |at, p| {
                let address = *at;
                *at = at.wrapping_add(p.ty().bytes() as u16);
                Some(Operand::Abs {
                    address,
                    ty: p.ty(),
                })
            })
            .collect()
    }
}
