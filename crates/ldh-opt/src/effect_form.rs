//! The effect check's events (effects.rs): what an op does that a pass
//! may not drop, add or reorder, in the form two programs are compared
//! by.
//!
//! An event is an op with an effect beyond its destination, or a store
//! to state. Its normal form keeps what the effect is and where it lands,
//! and erases what the passes legitimately move:
//!
//! - every operand an op reads as a value (forwarding and folding replace
//!   a read by another place or a constant, so values are not compared;
//!   what each reads is kept apart, in [`Reads`], for the order of stores);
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

use ldh_ir::lir::{Arith, Op, Operand, Term};
use ldh_tables::Scalar;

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
    /// Whether this is the program before the pass, whose tests fold may
    /// have decided.
    pub justify: bool,
    /// What fold decides of the tests before the pass, for both programs
    /// to find their loops by (effect_walk.rs ▸ `retreating`).
    pub arms: &'a crate::effect_walk::Arms<'a>,
}

/// Bytes of state by their first and their count: an absolute address, or
/// an offset from the base in a space of its own above the addresses
/// ([`BASED`]), since what a base reaches is a slot's fields and no `var`.
pub(crate) type Span = (u32, u16);

/// Where the offsets from a base begin, in a [`Span`].
pub(crate) const BASED: u32 = 0x1_0000;

/// The state bytes an op reads: the places it names that resolve to fixed
/// bytes or an offset from the base, and whether it reads any it cannot
/// name (a place through a pointer no fact resolves, an array or a map the
/// op indexes itself).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct Reads {
    pub any: bool,
    /// First byte and count, sorted.
    pub spans: Vec<Span>,
}

impl Reads {
    pub fn is_empty(&self) -> bool {
        !self.any && self.spans.is_empty()
    }

    /// Whether a read may touch a byte of a store of `bytes`. A store whose
    /// bytes are not fixed (`None`, a place through a pointer no fact
    /// resolves) is touched only by a read that may reach anywhere: a read
    /// of a fixed place is taken not to reach it, which is a blind spot
    /// (effects.rs), where the other choice refuses the stores `live` adds.
    pub fn hits(&self, bytes: Option<Span>) -> bool {
        match bytes {
            None => self.any,
            Some((a, n)) => {
                self.any
                    || self
                        .spans
                        .iter()
                        .any(|&(b, m)| a < b + u32::from(m) && b < a + u32::from(n))
            }
        }
    }

    /// These reads but the span `span`, when it is one of them.
    pub fn without(&self, span: Option<Span>) -> Reads {
        Reads {
            any: self.any,
            spans: self
                .spans
                .iter()
                .copied()
                .filter(|s| Some(*s) != span)
                .collect(),
        }
    }

    /// What both sets say a read may touch: a read in both, and what one
    /// reads of a set that reads any.
    pub fn both(a: &Reads, b: &Reads) -> Reads {
        let mut r = Reads {
            any: a.any && b.any,
            spans: Vec::new(),
        };
        for s in &a.spans {
            if b.any || b.spans.contains(s) {
                r.add(&Reads {
                    any: false,
                    spans: vec![*s],
                });
            }
        }
        for s in &b.spans {
            if a.any {
                r.add(&Reads {
                    any: false,
                    spans: vec![*s],
                });
            }
        }
        r
    }

    pub fn add(&mut self, other: &Reads) {
        self.any |= other.any;
        for s in &other.spans {
            if let Err(at) = self.spans.binary_search(s) {
                self.spans.insert(at, *s);
            }
        }
    }
}

/// One effect, by its normal form.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Event {
    pub key: String,
    /// Whether it is a store of an op with no other effect.
    pub plain: bool,
    /// For a plain store to a place of fixed bytes: its first byte and
    /// count, which says what it may be reordered with.
    pub bytes: Option<Span>,
    /// A plain store's reads: those of the ops between it and the store
    /// before it (`pre`, which no event shows), and its own op's.
    pub pre: Reads,
    pub own: Reads,
    /// A plain store of a constant.
    pub konst: bool,
    /// A plain store `d = x ± k` (wrapped, one type): the bytes of `x` when
    /// fixed. `delta` is `k` when `x` is `d` itself.
    pub chain: Option<Option<Span>>,
    pub delta: Option<(i64, Scalar)>,
    /// Not an event: reads the ops between stores made, to be placed in the
    /// run where the code goes on past a block's end.
    pub mark: bool,
}

impl Event {
    fn blank(key: String) -> Event {
        Event {
            key,
            plain: false,
            bytes: None,
            pre: Reads::default(),
            own: Reads::default(),
            konst: false,
            chain: None,
            delta: None,
            mark: false,
        }
    }

    /// The reads `pre` holds, as a run's marker.
    pub fn mark(reads: Reads) -> Event {
        Event {
            plain: true,
            pre: reads,
            mark: true,
            ..Event::blank("mark".to_owned())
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
        Operand::Abs { address, ty } => Some((u32::from(address), ty.bytes() as u16)),
        Operand::Base { offset, ty } => Some((BASED + u32::from(offset), ty.bytes() as u16)),
        _ => None,
    };
    Event {
        plain: true,
        bytes,
        ..Event::blank(format!("store {w:?}"))
    }
}

/// The bytes `o` is, when it is state of fixed bytes or an offset from the
/// base.
fn fixed(o: &Operand, ctx: &Ctx) -> Option<Span> {
    match *o {
        Operand::Abs { address, ty } if memory(o, ctx.private) => {
            Some((u32::from(address), ty.bytes() as u16))
        }
        Operand::Base { offset, ty } => Some((BASED + u32::from(offset), ty.bytes() as u16)),
        _ => None,
    }
}

/// The state the place `p` is, as a read: its bytes, or any when they are
/// not fixed. A value that moves is no state.
fn add_place(r: &mut Reads, p: &Operand, ctx: &Ctx) {
    match p {
        Operand::Imm { .. } | Operand::Tmp { .. } => {}
        p => match fixed(p, ctx) {
            Some(span) => r.add(&Reads {
                any: false,
                spans: vec![span],
            }),
            None if scratch(p, ctx) => {}
            None => r.any = true,
        },
    }
}

/// What a terminator reads of state: a test's operands.
pub(crate) fn term_reads(t: &Term, ctx: &Ctx, facts: &Facts) -> Reads {
    let mut r = Reads::default();
    for o in ops::term_reads(t) {
        let p = place(o, ctx, facts, 0);
        if let Operand::Ind { ptr, .. } = p
            && !ctx.private.contains(ptr)
        {
            r.add(&Reads {
                any: false,
                spans: vec![(u32::from(ptr), 2)],
            });
        }
        add_place(&mut r, &p, ctx);
    }
    r
}

/// What `op` reads of state, named as the normal form names places. A
/// pointer's own bytes are read wherever a place goes through it, and an
/// op that reads an array, a map or a table by itself reads any.
///
/// `dst` is the place the op stores, when it is a store: a read of it
/// (`x = x + b`) is left out, since it can touch no other store's bytes.
pub(crate) fn reads(op: &Op, ctx: &Ctx, facts: &Facts, dst: Option<&Operand>) -> Reads {
    let mut r = Reads::default();
    if matches!(
        op,
        Op::LoadAt { .. } | Op::PropsAt { .. } | Op::TileAt { .. }
    ) {
        r.any = true;
    }
    let mut note = |o: &Operand, value: bool| {
        let p = place(o, ctx, facts, 0);
        // A pointer a fact resolves is not read (forward replaces the
        // place by the one it holds).
        if let Operand::Ind { ptr, .. } = p
            && !ctx.private.contains(ptr)
        {
            r.add(&Reads {
                any: false,
                spans: vec![(u32::from(ptr), 2)],
            });
        }
        if !value {
            return;
        }
        // A read of the store's own bytes, by whatever type (a cast of
        // `x` into `x`), is its own.
        if dst == Some(&p) {
            return;
        }
        if let (Some(d), Some(r)) = (dst.and_then(|d| fixed(d, ctx)), fixed(&p, ctx))
            && d.0 < r.0 + u32::from(r.1)
            && r.0 < d.0 + u32::from(d.1)
        {
            return;
        }
        add_place(&mut r, &p, ctx);
    };
    for o in ops::reads(op) {
        note(o, true);
    }
    if let Op::Shift { dst, .. } | Op::ShiftBy { dst, .. } = op {
        note(dst, true);
    }
    for w in ops::writes(op) {
        note(&w, false);
    }
    if let Op::Addr { of, .. } = op {
        note(of, false);
    }
    r
}

/// What a plain store of `op` is, beyond where it lands: a constant, or a
/// sum of a constant (fold's chains, 06 Revision 610).
fn shape(e: &mut Event, op: &Op, ctx: &Ctx, facts: &Facts) {
    match op {
        Op::Copy {
            src: Operand::Imm { .. },
            ..
        } => e.konst = true,
        Op::Bin {
            op: arith @ (Arith::Add | Arith::Sub),
            dst,
            a,
            b: Operand::Imm { value, ty },
        } if *ty == dst.ty() && a.ty() == *ty && *ty != Scalar::Bool => {
            let (d, x) = (place(dst, ctx, facts, 0), place(a, ctx, facts, 0));
            e.chain = Some(fixed(&x, ctx));
            if d == x && fixed(&d, ctx).is_some() {
                let k = if *arith == Arith::Add {
                    *value
                } else {
                    -*value
                };
                e.delta = Some((ty.wrap(i128::from(k)), *ty));
            }
        }
        _ => {}
    }
}

/// `op`'s event, when it has one, given what the ops since the last
/// event read (`pre`). A call is no event: the walk expands it.
pub(crate) fn event(op: &Op, ctx: &Ctx, facts: &Facts, pre: &Reads) -> Option<Event> {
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
            let dst = ops::writes(op)
                .iter()
                .map(|w| place(w, ctx, facts, 0))
                .find(|w| !scratch(w, ctx))?;
            let mut e = plain(dst.clone());
            e.pre = pre.clone();
            e.own = reads(op, ctx, facts, Some(&dst));
            shape(&mut e, op, ctx, facts);
            Some(e)
        }
        Effect::State | Effect::Barrier => Some(Event::blank(erased(op, ctx, facts))),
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
