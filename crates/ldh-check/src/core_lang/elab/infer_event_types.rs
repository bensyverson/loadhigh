//! One event's payload as the inference has it (infer_events.rs drives
//! it): its count, each position's type and the `emit` that gave it, and
//! the literals passed at each position.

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
    /// The most values any `emit` of the event passes, an `emit` refused
    /// for its count included.
    pub widest: usize,
    pub values: Vec<u32>,
    /// Per value typed by an `emit` that reads no binder, that `emit`, and
    /// the literal `emit`s before it (rank, line, literals), in source
    /// order: a literal there the type does not hold is refused at the
    /// typed `emit`, the later one (04:30; review rv49 F4).
    pub typed_at: Vec<Option<Rank>>,
    pub early: Vec<Vec<(Rank, u32, Vec<Lit>)>>,
    /// Per value, its literal `emit`s before its typing `emit`, which are
    /// refused there, not at themselves.
    pub held: Vec<Vec<Passed>>,
}

impl EmitLines {
    /// The line D-EMIT-MISMATCH names for value `i`.
    pub(super) fn line_for(&self, i: usize) -> u32 {
        self.values.get(i).copied().unwrap_or(self.count)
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

/// What a relay did to the position it passes a value to.
pub(super) enum Relayed {
    /// Typed it.
    Typed,
    /// Added literals to it, untyped still.
    Literals,
    Nothing,
}

/// One event's payload.
pub(super) struct Payload {
    /// The earliest `emit`, whose count the event takes.
    first: Rank,
    count: usize,
    /// Per position, the earliest `emit` that passed a typed value there in
    /// step 1, every binder untyped (one reading no binder, or a relay
    /// whose value's type is its own, not its binder's), and its type.
    typed: Vec<Option<(Rank, Type)>>,
    /// Per position, the literals each `emit` reading no binder passed
    /// there.
    literals: Vec<Vec<Passed>>,
    /// Per position, the literals each relay passed there before the
    /// position was typed: kept apart, since only step 3 reads them.
    relayed: Vec<Vec<Passed>>,
    /// Per position, its type once given, never changed after, and the
    /// `emit` that gave it.
    assigned: Vec<Option<(Rank, Type)>>,
}

impl Payload {
    pub(super) fn new(first: Rank, count: usize) -> Self {
        Payload {
            first,
            count,
            typed: vec![None; count],
            literals: vec![Vec::new(); count],
            relayed: vec![Vec::new(); count],
            assigned: vec![None; count],
        }
    }

    /// How many values the event's earliest `emit` passes.
    pub(super) fn count(&self) -> usize {
        self.count
    }

    /// Notes what the `emit` at `rank` passes at each position in step 1,
    /// every binder untyped, `emit`s met in source order: an `emit` of
    /// another count types nothing. A typed value there types the position
    /// whether or not it reads a binder (`relays[i]`), since a relay's value
    /// typed while its binders are not has a type of its own (`table[a]`,
    /// rulings ▸ Sixty-eighth round 2); a relay's literals wait with the
    /// others for step 3 (review rv57 F1). Whether it passed literals.
    pub(super) fn source(&mut self, rank: Rank, caps: &[Cap], relays: &[bool]) -> bool {
        if caps.len() != self.count {
            return false;
        }
        let mut literals = false;
        for (i, c) in caps.iter().enumerate() {
            match c {
                Cap::Typed(t) if self.typed[i].is_none() => self.typed[i] = Some((rank, t.clone())),
                Cap::Literals(l) if relays.get(i).copied().unwrap_or(false) => {
                    self.relayed[i].push((rank, l.clone()));
                    literals = true;
                }
                Cap::Literals(l) => {
                    self.literals[i].push((rank, l.clone()));
                    literals = true;
                }
                _ => {}
            }
        }
        literals
    }

    /// Gives each position the earliest typed value an `emit` reading no
    /// binder passed there (04:30). Whether any was typed.
    pub(super) fn settle_typed(&mut self) -> bool {
        let mut any = false;
        for i in 0..self.count {
            if let Some(t) = &self.typed[i] {
                self.assigned[i] = Some(t.clone());
                any = true;
            }
        }
        any
    }

    /// Gives each position still untyped where literals were passed the
    /// smallest type holding them all, `u8` or `fx` by default (04:30,
    /// Revision 98): a literal constrains nothing, so this waits until no
    /// typed value can reach the position. Whether any was typed.
    pub(super) fn settle_literals(&mut self) -> bool {
        let mut any = false;
        for i in 0..self.count {
            if self.assigned[i].is_some() {
                continue;
            }
            let passed = || self.literals[i].iter().chain(&self.relayed[i]);
            let all: Vec<Lit> = passed().flat_map(|p| p.1.clone()).collect();
            let first = passed().map(|p| p.0).min();
            self.assigned[i] = default_scalar(&all)
                .zip(first)
                .map(|(s, r)| (r, Type::Scalar(s)));
            any |= self.assigned[i].is_some();
        }
        any
    }

    /// Gives position `i` the type a relay at `rank` passes, if nothing has
    /// typed it yet; a relay passing literals adds them to the position's
    /// (again for each run of its handler, which changes no smallest type
    /// and keeps this linear).
    pub(super) fn relay(&mut self, i: usize, rank: Rank, cap: &Cap) -> Relayed {
        if self.assigned.get(i).is_none_or(Option::is_some) {
            return Relayed::Nothing;
        }
        match cap {
            Cap::Typed(t) => {
                self.assigned[i] = Some((rank, t.clone()));
                Relayed::Typed
            }
            Cap::Literals(l) => {
                self.relayed[i].push((rank, l.clone()));
                Relayed::Literals
            }
            Cap::Nothing => Relayed::Nothing,
        }
    }

    /// Gives every untyped position `ty`, for a look at the relays that
    /// would build on it (infer_events.rs ▸ self_built); the positions.
    pub(super) fn assume(&mut self, ty: &Type) -> Vec<usize> {
        let mut at = Vec::new();
        for (i, a) in self.assigned.iter_mut().enumerate() {
            if a.is_none() {
                *a = Some((self.first, ty.clone()));
                at.push(i);
            }
        }
        at
    }

    pub(super) fn types(&self) -> Vec<Option<Type>> {
        self.assigned
            .iter()
            .map(|a| a.as_ref().map(|(_, t)| t.clone()))
            .collect()
    }

    /// The lines D-EMIT-MISMATCH names, `line` giving an `emit`'s line.
    pub(super) fn lines(&self, line: impl Fn(Rank) -> u32) -> EmitLines {
        let mut lines = EmitLines {
            count: line(self.first),
            ..EmitLines::default()
        };
        for i in 0..self.count {
            let typing = self.assigned[i].as_ref().map_or(self.first, |a| a.0);
            lines.values.push(line(typing));
            let typed_at = self.typed[i].as_ref().map(|t| t.0);
            let held = typed_at.map_or_else(Vec::new, |r| self.literals_before(i, r));
            lines.early.push(
                held.iter()
                    .map(|(r, l)| (*r, line(*r), l.clone()))
                    .collect(),
            );
            lines.held.push(held);
            lines.typed_at.push(typed_at);
        }
        lines
    }

    /// The literal `emit`s at position `i` before the `emit` at `rank`, in
    /// source order.
    fn literals_before(&self, i: usize, rank: Rank) -> Vec<Passed> {
        let mut early: Vec<Passed> = self.literals[i]
            .iter()
            .filter(|(at, _)| *at < rank)
            .cloned()
            .collect();
        early.sort_by_key(|e| e.0);
        early
    }
}
