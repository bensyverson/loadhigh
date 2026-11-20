//! References across a spawn that replaces their member (leaf NTixAa;
//! review rv159 F1; patterns.md Errata 116). The checked form (refs.rs)
//! rests on a slot being freed only in phase 5, so that a reference as a
//! value, its slot's address alone, names an actor live for the rest of
//! the tick. A spawn into a full `recycle` pool frees and refills a slot
//! mid-tick (recycles.rs), and the interpreter bumps the replaced member's
//! generation at the statement, so every reference held to it reads
//! `none` from then on (04 ▸ 3 ▸ Recycling pools; ldh-interp memory.rs ▸
//! resolve). So in a program with a `recycle` pool:
//!
//! - every reference is kept in the checked form, a script's locals
//!   included, though no place that outlives a tick holds one
//!   (refs.rs ▸ RefForm::of);
//! - a `for` item's generation is read from its slot when its iteration
//!   starts, not when the item is used ([`Lower::stamp_item`]), since the
//!   body may replace it;
//! - a task's actor parameter is its address and generation, as an
//!   optional reference parameter is, not a pointer alone (frames.rs),
//!   since the task's body may replace it.
//!
//! What else can hold a reference across a statement holds its
//! generation already: a stored one, a frame's local, an `if let` binder.
//! A K1 routine's actor pointer cannot see a replacement (the ROM lowers
//! no spawn in a routine, code.rs), nor can `any`'s or `all`'s `it` (an
//! expression spawns nothing). An `on hit` binder is not lowered as a
//! value; when it is, it needs its generation at the handler's entry
//! (ldh-oracle recycle_refs.rs). A program with no `recycle` pool lowers
//! as before.

use ldh_ir::ast::{self, Origin};
use ldh_ir::lir::{Op, Operand};
use ldh_tables::Scalar;

use crate::LowerError;
use crate::code::Lower;
use crate::refs::{RefForm, SLOT_GEN};

/// Whether a spawn can free and refill a slot within a tick: the program
/// has a `recycle` pool.
pub(crate) fn replaces_mid_tick(p: &ast::Program) -> bool {
    p.pools.iter().any(|x| x.recycle)
}

/// Whether callable `c`'s actor parameters are kept as their address and
/// generation rather than as a pointer.
pub(crate) fn actor_param_by_value(p: &ast::Program, c: &ast::CallableDecl) -> bool {
    c.kind == ast::CallableKind::Task && replaces_mid_tick(p)
}

impl Lower<'_> {
    /// At a `for` iteration's start, the item's slot generation copied
    /// into a temporary that the body's uses of the item read (None where
    /// no spawn can replace the item).
    pub(crate) fn stamp_item(&mut self, o: &Origin) -> Result<Option<Operand>, LowerError> {
        if !replaces_mid_tick(self.m.p) || self.m.refs != RefForm::Checked {
            return Ok(None);
        }
        let generation = self.temp_of(Scalar::U8, o)?;
        self.op(
            o,
            Op::Copy {
                dst: generation.clone(),
                src: Operand::Base {
                    offset: SLOT_GEN,
                    ty: Scalar::U8,
                },
            },
        );
        Ok(Some(generation))
    }
}
