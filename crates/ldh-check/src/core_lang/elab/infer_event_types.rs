//! One event's payload as the inference has it so far (infer_events.rs
//! drives the worklist): its count, each position's type and the `emit`
//! that gave it, the literals passed at each position, and the cap on the
//! changes a re-run `emit` makes at its own place (rulings ▸ Sixty-fifth
//! round 2). Recording an `emit` says whether the bodies binding or
//! emitting the event run again.

use std::collections::HashMap;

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
    /// one (04:30; review rv49 F4).
    pub typed_at: Vec<Option<Rank>>,
    pub early: Vec<Vec<(Rank, u32, Vec<Lit>)>>,
}

/// One event as the inference has it so far.
pub(super) struct EventTypes {
    /// The earliest `emit` met so far, whose count the event takes.
    first: Rank,
    count: usize,
    /// Each position's type and the `emit` that gave it; the literal
    /// fallback's rank is `(u32::MAX, u32::MAX)`, so any typed `emit`
    /// replaces it.
    values: Vec<Option<(Rank, Type)>>,
    /// The literals each `emit` of the event's count passed, by position.
    literals: Vec<HashMap<Rank, Vec<Lit>>>,
    /// Per position, how many times its `emit` changed the type at its own
    /// rank.
    rechanged: Vec<usize>,
    /// The first position whose change the cap refused, and the `emit`
    /// that made it: the payload has no one type (infer_events_untyped.rs).
    pub(super) capped: Option<(usize, Rank)>,
}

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
            values: vec![None; count],
            literals: vec![HashMap::new(); count],
            rechanged: vec![0; count],
            capped: None,
        }
    }

    /// Records the `emit` at `rank`. A re-run `emit` changes the type at
    /// its own rank at most `cap` times per position: a relay that builds
    /// a new type from its own binder around a cycle (`[x]` of `x`) has no
    /// fixed point, and the cap ends it, the payload then D-ANNOTATION-NEEDED
    /// (rulings ▸ Sixty-fifth round 2). The cap is the program's count of
    /// `emit`s, now a backstop: cycles of plain relays are typed as classes
    /// and a relay building from its own binder is stopped at its `emit`
    /// (infer_event_relays.rs; part 12 Revisions 14 and 18).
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
            match c {
                Cap::Typed(t) => {
                    let slot = &mut self.values[i];
                    match slot {
                        Some((r, _)) if *r < rank => continue,
                        Some((r, old)) if *r == rank => {
                            if old == t {
                                continue;
                            }
                            if self.rechanged[i] >= cap {
                                self.capped.get_or_insert((i, rank));
                                continue;
                            }
                            self.rechanged[i] += 1;
                        }
                        _ => {}
                    }
                    if slot.as_ref().is_none_or(|(_, old)| old != t) && out == Recorded::Kept {
                        out = Recorded::Changed;
                    }
                    *slot = Some((rank, t.clone()));
                }
                Cap::Literals(l) => {
                    self.literals[i].insert(rank, l.clone());
                }
                Cap::Nothing => {}
            }
        }
        out
    }

    /// Types each position no typed value reached by its literals;
    /// whether any changed.
    pub(super) fn by_literals(&mut self) -> bool {
        let mut changed = false;
        for (slot, lits) in self.values.iter_mut().zip(&self.literals) {
            if slot.is_some() || lits.is_empty() {
                continue;
            }
            let all: Vec<Lit> = lits.values().flatten().copied().collect();
            if let Some(s) = default_scalar(&all) {
                *slot = Some((LITERAL_RANK, Type::Scalar(s)));
                changed = true;
            }
        }
        changed
    }

    /// Position `i`'s type and the `emit` that gave it, when a typed value
    /// gave it (not its literals).
    pub(super) fn typed(&self, i: usize) -> Option<(Rank, &Type)> {
        match self.values.get(i)? {
            Some((r, t)) if *r != LITERAL_RANK => Some((*r, t)),
            _ => None,
        }
    }

    /// The literals passed at position `i`, and where each `emit` stands.
    pub(super) fn literals_at(&self, i: usize) -> impl Iterator<Item = (Rank, &Lit)> {
        self.literals
            .get(i)
            .into_iter()
            .flat_map(|m| m.iter().flat_map(|(r, ls)| ls.iter().map(|l| (*r, l))))
    }

    pub(super) fn types(&self) -> Vec<Option<Type>> {
        self.values
            .iter()
            .map(|v| v.as_ref().map(|(_, t)| t.clone()))
            .collect()
    }

    /// The ranks D-EMIT-MISMATCH names: the earliest `emit`'s, and each
    /// value's typing `emit`'s.
    pub(super) fn ranks(&self) -> (Rank, Vec<Rank>) {
        let values = self
            .values
            .iter()
            .zip(&self.literals)
            .map(|(v, lits)| match v {
                Some((r, _)) if *r != LITERAL_RANK => *r,
                _ => lits.keys().min().copied().unwrap_or(self.first),
            })
            .collect();
        (self.first, values)
    }

    /// Per value, the typed `emit` that typed it, and the literal `emit`s
    /// before that one in source order.
    pub(super) fn early_literals(&self) -> (Vec<Option<Rank>>, Vec<Vec<Passed>>) {
        self.values
            .iter()
            .zip(&self.literals)
            .map(|(v, lits)| match v {
                Some((r, _)) if *r != LITERAL_RANK => {
                    let mut early: Vec<Passed> = lits
                        .iter()
                        .filter(|(at, _)| *at < r)
                        .map(|(at, l)| (*at, l.clone()))
                        .collect();
                    early.sort_by_key(|e| e.0);
                    (Some(*r), early)
                }
                _ => (None, Vec::new()),
            })
            .unzip()
    }
}
