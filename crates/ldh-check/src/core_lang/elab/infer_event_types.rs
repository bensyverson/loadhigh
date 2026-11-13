//! One event's payload as the inference has it so far (infer_events.rs
//! drives the worklist): its count, each position's type and the `emit`
//! that gave it, the literals passed at each position, and the cap on the
//! changes a re-run `emit` makes at its own place (rulings ▸ Sixty-fifth
//! round 2). Recording an `emit` says whether the bodies binding or
//! emitting the event run again.

use std::collections::{BTreeMap, HashMap};

use ldh_ir::ast::Type;

use super::Lit;
use super::if_expr::default_scalar;

/// Where an `emit` stands: its file and offset.
pub(super) type Rank = (u32, u32);

/// The literals one `emit` passed at one position, and where it stands.
pub(super) type Passed = (Rank, Vec<Lit>);

/// What one `emit` passes at one position, as `check` gave it.
#[derive(Clone)]
pub(crate) enum Cap {
    Typed(Type),
    Literals(Vec<Lit>),
    Nothing,
}

/// The lines D-EMIT-MISMATCH names for one event: its earliest `emit`'s,
/// which fixed the count, and per value the `emit` that typed it (its
/// earliest literal one's for a value typed by its literals).
#[derive(Clone, Default)]
pub(crate) struct EmitLines {
    pub count: u32,
    pub values: Vec<u32>,
    /// Per value, the typed `emit` that typed it, and the literal `emit`s
    /// before it (rank, line, literals), in source order: a literal there
    /// the type does not hold is refused at the typed `emit`, the later
    /// one (04:30; review rv49 F4). For a value in a class, the class's
    /// typing `emit` and the literals before it into any of its values,
    /// at the value that `emit` typed it at (review rv51 F7).
    pub typed_at: Vec<Option<Rank>>,
    pub early: Vec<Vec<(Rank, u32, Vec<Lit>)>>,
    /// Per value, its own literal `emit`s before its typing `emit`, which
    /// are refused there, not at themselves.
    pub held: Vec<Vec<Passed>>,
    /// Per value in a class typed by another value of the same `emit`: that
    /// `emit`, and the line of the relay that makes the two one, which its
    /// D-EMIT-MISMATCH names in place of its own (review rv51 F4).
    pub relayed: Vec<Option<(Rank, u32)>>,
}

impl EmitLines {
    /// The line D-EMIT-MISMATCH names for value `i` of the `emit` at
    /// `rank`.
    pub(super) fn line_for(&self, i: usize, rank: Rank) -> u32 {
        match self.relayed.get(i) {
            Some(Some((r, line))) if *r == rank => *line,
            _ => self.values.get(i).copied().unwrap_or(self.count),
        }
    }

    /// The literals the `emit` at `rank` passed at value `i` before the
    /// `emit` that typed it, if it is one of those.
    pub(super) fn held_at(&self, i: usize, rank: Rank) -> Option<&[Lit]> {
        self.held
            .get(i)?
            .iter()
            .find(|(r, _)| *r == rank)
            .map(|(_, l)| l.as_slice())
    }
}

/// One event as the inference has it so far.
pub(super) struct EventTypes {
    /// The earliest `emit` met so far, whose count the event takes.
    first: Rank,
    count: usize,
    /// Per position, every typed value an `emit` of the event's count
    /// passed, by rank: the earliest types the position, and an `emit` that
    /// later passes something else hands it to the next (review rv51 F8: a
    /// relay out of a self-built event cleared its own record).
    typed: Vec<BTreeMap<Rank, Type>>,
    /// The literals each `emit` of the event's count passed, by position.
    literals: Vec<HashMap<Rank, Vec<Lit>>>,
    /// Per position, the smallest type holding its literals, once the
    /// queued work is done, for a position no typed value reaches.
    fallback: Vec<Option<Type>>,
    /// Per position, how many times an `emit` replaced its own record.
    rechanged: Vec<usize>,
    /// The first position whose change the cap refused, and the `emit`
    /// that made it: the payload has no one type (infer_events_untyped.rs).
    pub(super) capped: Option<(usize, Rank)>,
    /// The positions an `emit` has re-typed at its own place
    /// [`ROTATING`] times, not yet looked at by the worklist's backstop.
    pub(super) rotating: Vec<Rotation>,
}

/// A position an `emit` keeps re-typing at its own place: the position,
/// the `emit`, and whether its last change put the old type strictly
/// inside the new one (a value built deeper each time around).
pub(super) struct Rotation {
    pub at: usize,
    pub rank: Rank,
    pub grows: bool,
}

/// How many times an `emit` replaces its own record before the worklist
/// looks for a cycle to join (infer_events.rs ▸ the backstop). A relay
/// carrying a type through changes its record when its binder's type
/// changes, which settles in a few steps; a cycle that rotates changes it
/// once each time around.
pub(super) const ROTATING: usize = 4;

/// The rank of a position's literal fallback: after every `emit`.
pub(super) const LITERAL_RANK: Rank = (u32::MAX, u32::MAX);

/// What recording an `emit` did to its event.
#[derive(PartialEq)]
pub(super) enum Recorded {
    Kept,
    /// A position's type changed: the handlers binding it run again.
    Changed,
    /// An earlier `emit` of another count reset the event: every body
    /// emitting it runs again too.
    Reset,
}

impl EventTypes {
    pub(super) fn new(first: Rank, count: usize) -> Self {
        EventTypes {
            first,
            count,
            typed: vec![BTreeMap::new(); count],
            literals: vec![HashMap::new(); count],
            fallback: vec![None; count],
            rechanged: vec![0; count],
            capped: None,
            rotating: Vec::new(),
        }
    }

    /// Records the `emit` at `rank`. A re-run `emit` replaces its own
    /// record (review rv48 F1), a typed value with another type, with
    /// literals or with nothing (its value now Unknown: review rv51 F8), at
    /// most `cap` times per position: a relay that builds a new type from
    /// its own binder around a cycle (`[x]` of `x`) has no fixed point, and
    /// the cap ends it, the payload then D-ANNOTATION-NEEDED (rulings ▸
    /// Sixty-fifth round 2). The cap is a last backstop behind others:
    /// cycles of plain relays are typed as classes, a relay building from
    /// its own binder is stopped at its `emit` (infer_event_relays.rs; part
    /// 12 Revisions 14 and 18), and a position an `emit` re-types
    /// [`ROTATING`] times is handed to the worklist, which joins the cycle
    /// re-typing it or finds it self-built (infer_events.rs); `cap` is
    /// above [`ROTATING`].
    pub(super) fn record(&mut self, rank: Rank, caps: &[Cap], cap: usize) -> Recorded {
        let mut out = Recorded::Kept;
        if rank < self.first {
            if caps.len() != self.count {
                *self = EventTypes::new(rank, caps.len());
                out = Recorded::Reset;
            }
            self.first = rank;
        }
        if caps.len() != self.count {
            return out;
        }
        for (i, c) in caps.iter().enumerate() {
            let had_type = self.typed[i].get(&rank);
            let had_lits = self.literals[i].get(&rank);
            let same = match c {
                Cap::Typed(t) => had_type == Some(t),
                Cap::Literals(l) => had_type.is_none() && had_lits == Some(l),
                Cap::Nothing => had_type.is_none() && had_lits.is_none(),
            };
            if same {
                continue;
            }
            if had_type.is_some() || had_lits.is_some() {
                if self.rechanged[i] >= cap {
                    self.capped.get_or_insert((i, rank));
                    continue;
                }
                self.rechanged[i] += 1;
                if self.rechanged[i] == ROTATING {
                    let grows = match (c, had_type) {
                        (Cap::Typed(t), Some(old)) => {
                            super::infer_event_relays::holds_inside(t, old)
                        }
                        _ => false,
                    };
                    self.rotating.push(Rotation { at: i, rank, grows });
                }
            }
            let before = self.current(i).cloned();
            self.typed[i].remove(&rank);
            self.literals[i].remove(&rank);
            match c {
                Cap::Typed(t) => {
                    self.typed[i].insert(rank, t.clone());
                }
                Cap::Literals(l) => {
                    self.literals[i].insert(rank, l.clone());
                }
                Cap::Nothing => {}
            }
            if self.current(i) != before.as_ref() && out == Recorded::Kept {
                out = Recorded::Changed;
            }
        }
        out
    }

    /// Position `i`'s type so far: its earliest typed value's, else its
    /// literals'.
    fn current(&self, i: usize) -> Option<&Type> {
        match self.typed[i].first_key_value() {
            Some((_, t)) => Some(t),
            None => self.fallback[i].as_ref(),
        }
    }

    /// Types each position no typed value reached by its literals;
    /// whether any changed.
    pub(super) fn by_literals(&mut self) -> bool {
        let mut changed = false;
        for i in 0..self.count {
            if !self.typed[i].is_empty() {
                continue;
            }
            let all: Vec<Lit> = self.literals[i].values().flatten().copied().collect();
            let new = default_scalar(&all).map(Type::Scalar);
            if new != self.fallback[i] {
                self.fallback[i] = new;
                changed = true;
            }
        }
        changed
    }

    /// Position `i`'s type and the `emit` that gave it, when a typed value
    /// gave it (not its literals).
    pub(super) fn typed(&self, i: usize) -> Option<(Rank, &Type)> {
        self.typed.get(i)?.first_key_value().map(|(r, t)| (*r, t))
    }

    /// The literals passed at position `i`, and where each `emit` stands.
    pub(super) fn literals_at(&self, i: usize) -> impl Iterator<Item = (Rank, &Lit)> {
        self.literals
            .get(i)
            .into_iter()
            .flat_map(|m| m.iter().flat_map(|(r, ls)| ls.iter().map(|l| (*r, l))))
    }

    pub(super) fn types(&self) -> Vec<Option<Type>> {
        (0..self.count).map(|i| self.current(i).cloned()).collect()
    }

    /// The ranks D-EMIT-MISMATCH names: the earliest `emit`'s, and each
    /// value's typing `emit`'s.
    pub(super) fn ranks(&self) -> (Rank, Vec<Rank>) {
        let values = (0..self.count)
            .map(|i| match self.typed(i) {
                Some((r, _)) => r,
                None => self.literals[i].keys().min().copied().unwrap_or(self.first),
            })
            .collect();
        (self.first, values)
    }

    /// The literal `emit`s at position `i` before the `emit` at `rank`, in
    /// source order.
    pub(super) fn literals_before(&self, i: usize, rank: Rank) -> Vec<Passed> {
        let mut early: Vec<Passed> = self
            .literals
            .get(i)
            .into_iter()
            .flatten()
            .filter(|(at, _)| **at < rank)
            .map(|(at, l)| (*at, l.clone()))
            .collect();
        early.sort_by_key(|e| e.0);
        early
    }

    /// Per value, the typed `emit` that typed it, and the literal `emit`s
    /// before that one in source order.
    pub(super) fn early_literals(&self) -> (Vec<Option<Rank>>, Vec<Vec<Passed>>) {
        (0..self.count)
            .map(|i| match self.typed(i) {
                Some((r, _)) => (Some(r), self.literals_before(i, r)),
                None => (None, Vec::new()),
            })
            .unzip()
    }
}
