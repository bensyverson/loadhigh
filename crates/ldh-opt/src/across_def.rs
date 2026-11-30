//! What across.rs forwards: a def, the reads it can stand in for, and the
//! writes that end it.

use ldh_ir::lir::{Cond, Op, Operand, Term};

use crate::across::Graph;
use crate::forward::rank;
use crate::ops::{self, Effect, Private, tracked};

/// What reads of the def's destination read instead.
pub(crate) enum Source {
    Place(Operand),
    Button(Cond),
}

/// A def to forward: `dst`, and what it holds.
pub(crate) struct Def {
    pub(crate) dst: Operand,
    pub(crate) source: Source,
}

impl Def {
    pub(crate) fn of(op: &Op, private: &Private) -> Option<Def> {
        let place = |o: &Operand| {
            tracked(o, private).is_some_and(|l| l.len() == usize::from(ops::width(o)))
        };
        let (dst, source) = match op {
            Op::Copy { dst, src }
                if place(src) && dst.ty() == src.ty() && !ops::overlap(dst, src) =>
            {
                (dst, Source::Place(src.clone()))
            }
            Op::Set { dst, cond } if of_a_button(cond) => (dst, Source::Button(cond.clone())),
            _ => return None,
        };
        place(dst).then(|| Def {
            dst: dst.clone(),
            source,
        })
    }

    /// Whether a read of the source costs more than one of the
    /// destination: a button's test is a frame byte's, and a cycle more
    /// than a temporary's.
    pub(crate) fn dearer(&self) -> bool {
        match &self.source {
            Source::Place(s) => rank(s) > rank(&self.dst),
            Source::Button(_) => matches!(self.dst, Operand::Tmp { .. }),
        }
    }

    /// Whether `op` may leave the destination or the source another value.
    pub(crate) fn spoiled_by(&self, op: &Op) -> bool {
        ops::effect(op) == Effect::Barrier
            // A replacing spawn runs the replaced member's `finally`
            // bodies (ldh-gb recycle.rs), which keeps the temporaries but
            // not the frames of what they call.
            || matches!(op, Op::Recycle { .. })
            || ops::writes(op).iter().any(|w| {
                ops::overlap(w, &self.dst)
                    || matches!(&self.source, Source::Place(s) if ops::overlap(w, s))
            })
    }

    /// `op` reading the source where it read the destination; None when it
    /// cannot, whole.
    pub(crate) fn instead(&self, op: &Op, graph: &Graph) -> Option<Op> {
        // A walk's op reads bytes it names by address alone, and an op that
        // writes the source may do so before its last read of it.
        if op.walks()
            || matches!(&self.source, Source::Place(s)
                if ops::writes(op).iter().any(|w| ops::overlap(w, s)))
        {
            return None;
        }
        let mut new = op.clone();
        match &self.source {
            Source::Place(s) => ops::reads_mut(&mut new, &mut |o, _| swap(o, &self.dst, s)),
            Source::Button(c) => {
                if let Op::Set { cond, .. } = &mut new {
                    test(cond, &self.dst, c);
                }
            }
        }
        (!graph.reads(&new, &self.dst)).then_some(new)
    }

    pub(crate) fn instead_term(&self, term: &Term, graph: &Graph) -> Option<Term> {
        let mut new = term.clone();
        match &self.source {
            Source::Place(s) => ops::term_reads_mut(&mut new, &mut |o, _| swap(o, &self.dst, s)),
            Source::Button(c) => {
                if let Term::If { cond, .. } = &mut new {
                    test(cond, &self.dst, c);
                }
            }
        }
        (!graph.term_reads(&new, &self.dst)).then_some(new)
    }
}

fn of_a_button(c: &Cond) -> bool {
    match c {
        Cond::Button { .. } => true,
        Cond::Not(c) => of_a_button(c),
        _ => false,
    }
}

/// Whether two operands name the same bytes of a temporary or a frame.
fn same_bytes(a: &Operand, b: &Operand) -> bool {
    ops::width(a) == ops::width(b)
        && match (a, b) {
            (Operand::Tmp { index: x, .. }, Operand::Tmp { index: y, .. }) => x == y,
            (Operand::Abs { address: x, .. }, Operand::Abs { address: y, .. }) => x == y,
            _ => false,
        }
}

/// `o`, if it is `d`, naming `s` instead, as the type it read it as.
fn swap(o: &mut Operand, d: &Operand, s: &Operand) {
    if !same_bytes(o, d) {
        return;
    }
    let ty = o.ty();
    match *s {
        Operand::Tmp { index, .. } => *o = Operand::Tmp { index, ty },
        Operand::Abs { address, .. } => *o = Operand::Abs { address, ty },
        _ => {}
    }
}

/// Each test of `d`'s truth in `c` made the button's own.
fn test(c: &mut Cond, d: &Operand, button: &Cond) {
    match c {
        Cond::Truthy(o) if same_bytes(o, d) => *c = button.clone(),
        Cond::Not(inner) => test(inner, d, button),
        _ => {}
    }
}

/// Whether `w` writes every byte of `d`.
pub(crate) fn covers(w: &Operand, d: &Operand) -> bool {
    let span = |o: &Operand| match *o {
        Operand::Tmp { index, .. } => Some((true, u32::from(index), u32::from(ops::width(o)))),
        Operand::Abs { address, .. } => Some((false, u32::from(address), u32::from(ops::width(o)))),
        _ => None,
    };
    matches!((span(d), span(w)), (Some((a, x, n)), Some((b, y, m)))
        if a == b && y <= x && x + n <= y + m)
}
