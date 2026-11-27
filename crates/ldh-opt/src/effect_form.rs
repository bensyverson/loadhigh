//! The effect check's events (effects.rs): what an op does that a pass
//! may not drop, add or reorder, in the form two programs are compared
//! by.
//!
//! An event is an op with an effect beyond its destination, or a store
//! to state. Its normal form keeps what the effect is and where it lands,
//! and erases what the passes legitimately move:
//!
//! - every operand an op reads as a value (forwarding and folding replace
//!   a read by another place or a constant, so values are not compared);
//! - a temporary or a private frame byte named as a destination
//!   ([`ops::Private`]), which are the values that move;
//! - what a call, an `emit` or a spawn keeps across it (`live_temps`),
//!   which forwarding cuts and inlining raises;
//! - how a place is spelled: a field at a fixed base is its absolute
//!   address (`absolute`), and a place through a pointer is the place the
//!   pointer is known to hold, whether the whole program agrees
//!   (`specialize`, [`Known`]) or an `Addr` earlier in the block says
//!   (`forward`, [`Facts`], read as forwarding reads it).
//!
//! A copy of a place onto itself, or of a place the block has just copied
//! from it, as forwarding finds it, is no store.

use ldh_ir::lir::{Op, Operand, Term};

use crate::forward::{Facts, forward_address, replace, shifted};
use crate::known::{Known, Target};
use crate::ops::{self, Effect, Private, Slot, memory};

/// What the normal form needs of the program a unit lies in.
pub(crate) struct Ctx<'a> {
    pub private: &'a Private,
    /// What each of the two programs compared says a pointer holds: a
    /// pass renames by the fact of the program it ran on, and a later one
    /// may know more, or less, than the earlier.
    pub known: [&'a Known; 2],
    /// The address the unit's base always holds, for a script that has one.
    pub base: Option<u16>,
    /// By routine: whether a call of it is spliced in where it stands.
    pub splice: &'a [bool],
}

/// One effect, by its normal form.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Event {
    pub key: String,
    /// Whether it is a store of an op with no other effect.
    pub plain: bool,
    /// For a plain store to a place of fixed bytes: its first byte and
    /// count, which says what it may be reordered with.
    pub bytes: Option<(u16, u16)>,
}

impl Event {
    /// Whether the two stores touch no byte in common, so either order
    /// leaves the same state (an op that is no plain store of a fixed
    /// place may not move past anything).
    pub fn commutes(&self, other: &Event) -> bool {
        match (self.bytes, other.bytes) {
            (Some((a, an)), Some((b, bn))) => {
                u32::from(a) + u32::from(an) <= u32::from(b)
                    || u32::from(b) + u32::from(bn) <= u32::from(a)
            }
            _ => false,
        }
    }
}

fn zero(o: &Operand) -> Operand {
    Operand::Imm {
        value: 0,
        ty: o.ty(),
    }
}

/// `o` as the place it names, in the form the passes' renamings agree on.
fn place(o: &Operand, ctx: &Ctx, facts: &Facts, depth: u8) -> Operand {
    match *o {
        Operand::Base { offset, ty } => match ctx.base.and_then(|b| b.checked_add(offset)) {
            Some(address) => Operand::Abs { address, ty },
            None => o.clone(),
        },
        Operand::Ind { ptr, offset, ty } if depth < 8 => {
            if let Some(at) = facts
                .place_at(ptr)
                .and_then(|place| shifted(place, offset, ty))
            {
                return self::place(&at, ctx, facts, depth + 1);
            }
            for k in ctx.known {
                if let Some(Target::Place(a)) = k.target(ptr)
                    && let Some(address) = a.checked_add(offset)
                {
                    return Operand::Abs { address, ty };
                }
            }
            o.clone()
        }
        _ => o.clone(),
    }
}

/// Whether the place is a value that moves (a temporary, a private
/// frame byte) rather than state, once [`place`] has named it.
fn scratch(o: &Operand, ctx: &Ctx) -> bool {
    !memory(o, ctx.private)
}

/// `o`, a place an op names, with a value that moves made one place.
fn named(o: &Operand, ctx: &Ctx, facts: &Facts) -> Operand {
    let o = place(o, ctx, facts, 0);
    if scratch(&o, ctx) { zero(&o) } else { o }
}

fn plain(w: Operand) -> Event {
    let bytes = match w {
        Operand::Abs { address, ty } => Some((address, ty.bytes() as u16)),
        _ => None,
    };
    Event {
        key: format!("store {w:?}"),
        plain: true,
        bytes,
    }
}

/// `op`'s event, when it has one. A call is no event: the walk expands
/// it.
pub(crate) fn event(op: &Op, ctx: &Ctx, facts: &Facts) -> Option<Event> {
    if matches!(op, Op::Call { .. }) {
        return None;
    }
    match ops::effect(op) {
        Effect::None => {
            if let Op::Copy { dst, src } = op {
                let mut s = src.clone();
                forward_address(&mut s, facts);
                replace(&mut s, Slot::Source, facts);
                // Also a copy of a place that, as the block has it, holds
                // what `dst` does: `x = t` after `t = x`.
                let held = facts.value_of(&s).cloned();
                let d = place(dst, ctx, facts, 0);
                if d == place(&s, ctx, facts, 0)
                    || held.is_some_and(|h| d == place(&h, ctx, facts, 0))
                {
                    return None;
                }
            }
            ops::writes(op)
                .iter()
                .map(|w| place(w, ctx, facts, 0))
                .find(|w| !scratch(w, ctx))
                .map(plain)
        }
        Effect::State | Effect::Barrier => Some(Event {
            key: erased(op, ctx, facts),
            plain: false,
            bytes: None,
        }),
    }
}

/// An op with an effect, its reads erased and its places named.
fn erased(op: &Op, ctx: &Ctx, facts: &Facts) -> String {
    let mut o = op.clone();
    ops::reads_mut(&mut o, &mut |x, _| *x = zero(x));
    match &mut o {
        Op::Spawn {
            args, live_temps, ..
        } => {
            args.iter_mut().for_each(|(_, x)| *x = zero(x));
            if live_temps.is_some() {
                *live_temps = Some(0);
            }
        }
        Op::Emit { live_temps, .. } | Op::Call { live_temps, .. } => *live_temps = 0,
        _ => {}
    }
    ops::early_mut(&mut o, &mut |x| *x = named(x, ctx, facts));
    format!("{o:?}")
}

/// A terminator with the operands it reads erased.
pub(crate) fn term_key(t: &Term) -> String {
    let mut t = t.clone();
    ops::term_reads_mut(&mut t, &mut |x, _| *x = zero(x));
    format!("{t:?}")
}
