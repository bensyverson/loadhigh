//! The classes of event payload values typed as one (design part 12 ▸
//! Inference that stays, Revision 18 and this leaf's revision): each cycle
//! of plain relays, found before the worklist (infer_event_relays.rs), and
//! the values a rotating cycle of other relays joins once the worklist
//! finds it re-typing them (infer_events.rs). A class takes the earliest
//! typed `emit` into any of its values from outside it, ties between
//! values of one `emit` going to its earlier value (review rv51 F4: the tie
//! went by hash order), or, with none, the smallest type holding every
//! literal passed to any of them.

use std::collections::HashMap;

use ldh_ir::ast::Type;

use super::if_expr::default_scalar;
use super::infer_event_types::{EventTypes, LITERAL_RANK, Passed, Rank};

/// A payload value: an event and a position.
pub(super) type Pos = (String, usize);

/// A class's type so far: the `emit` that gave it (`LITERAL_RANK` for its
/// literals) and the value that `emit` passed it at.
#[derive(Clone)]
pub(super) struct Pooled {
    pub rank: Rank,
    pub at: Option<Pos>,
    pub ty: Type,
}

/// The classes, joined as a union-find of class ids.
#[derive(Default)]
pub(super) struct Classes {
    of: HashMap<Pos, usize>,
    parent: Vec<usize>,
    /// At a root, its values, sorted.
    members: Vec<Vec<Pos>>,
    /// Per event, the classes (maybe joined since) holding a value of it.
    by_event: HashMap<String, Vec<usize>>,
    /// At a root, its type so far.
    pooled: Vec<Option<Pooled>>,
}

impl Classes {
    /// A new class of the values `ms`, none in a class yet.
    pub(super) fn add(&mut self, mut ms: Vec<Pos>) -> usize {
        let c = self.parent.len();
        ms.sort();
        for p in &ms {
            self.of.insert(p.clone(), c);
            self.by_event.entry(p.0.clone()).or_default().push(c);
        }
        self.parent.push(c);
        self.members.push(ms);
        self.pooled.push(None);
        c
    }

    fn find(&self, mut c: usize) -> usize {
        while self.parent[c] != c {
            c = self.parent[c];
        }
        c
    }

    /// The class of value `i` of `event`.
    pub(super) fn class(&self, event: &str, i: usize) -> Option<usize> {
        // A lookup by a borrowed pair needs an owned key here; classes are
        // few beside the values, so the copy is cheap.
        self.of.get(&(event.to_owned(), i)).map(|c| self.find(*c))
    }

    /// Whether `a` and `b` are values of one class.
    pub(super) fn same(&self, a: (&str, usize), b: (&str, usize)) -> bool {
        self.class(a.0, a.1)
            .is_some_and(|c| self.class(b.0, b.1) == Some(c))
    }

    /// Joins the values `ps` into one class (review rv51's backstop: a
    /// cycle the worklist keeps re-typing); the class, typed afresh.
    pub(super) fn join(&mut self, ps: &[Pos]) -> Option<usize> {
        let mut roots: Vec<usize> = Vec::new();
        for p in ps {
            let c = match self.class(&p.0, p.1) {
                Some(c) => c,
                None => self.add(vec![p.clone()]),
            };
            roots.push(c);
        }
        roots.sort_unstable();
        roots.dedup();
        let (&root, rest) = roots.split_first()?;
        for &c in rest {
            self.parent[c] = root;
            let moved = std::mem::take(&mut self.members[c]);
            self.members[root].extend(moved);
            self.pooled[c] = None;
        }
        self.members[root].sort();
        self.pooled[root] = None;
        Some(root)
    }

    /// The events with a value in class `c`.
    pub(super) fn member_events(&self, c: usize) -> impl Iterator<Item = &str> {
        self.members[self.find(c)].iter().map(|(e, _)| e.as_str())
    }

    /// Recomputes the classes holding a value of `event` (every class when
    /// None): each takes its earliest typed `emit`; with none, its literals
    /// when `literals` (once the work queued is done, as an event's own
    /// literals type it), else what it had. The classes whose type changed.
    pub(super) fn repool(
        &mut self,
        state: &HashMap<String, EventTypes>,
        event: Option<&str>,
        literals: bool,
    ) -> Vec<usize> {
        let mut cs: Vec<usize> = match event {
            Some(e) => self
                .by_event
                .get(e)
                .map(|v| v.iter().map(|c| self.find(*c)).collect())
                .unwrap_or_default(),
            None => (0..self.parent.len())
                .filter(|c| self.parent[*c] == *c)
                .collect(),
        };
        cs.sort_unstable();
        cs.dedup();
        let mut changed = Vec::new();
        for c in cs {
            let new = self.pool(state, c, literals);
            if new.as_ref().map(|n| &n.ty) != self.pooled[c].as_ref().map(|o| &o.ty) {
                changed.push(c);
            }
            self.pooled[c] = new;
        }
        changed
    }

    fn pool(
        &self,
        state: &HashMap<String, EventTypes>,
        c: usize,
        literals: bool,
    ) -> Option<Pooled> {
        let mut best: Option<(Rank, &Pos, &Type)> = None;
        let mut lits = Vec::new();
        for p in &self.members[c] {
            let Some(t) = state.get(&p.0) else { continue };
            if let Some((r, ty)) = t.typed(p.1)
                && best.is_none_or(|b| (r, p.1) < (b.0, b.1.1))
            {
                best = Some((r, p, ty));
            }
            lits.extend(t.literals_at(p.1).map(|(_, l)| *l));
        }
        if let Some((rank, at, ty)) = best {
            return Some(Pooled {
                rank,
                at: Some(at.clone()),
                ty: ty.clone(),
            });
        }
        if literals {
            return default_scalar(&lits).map(|s| Pooled {
                rank: LITERAL_RANK,
                at: None,
                ty: Type::Scalar(s),
            });
        }
        self.pooled[c].clone().filter(|p| p.rank == LITERAL_RANK)
    }

    /// Event `name`'s payload `p` so far, with each value in a class the
    /// class's type.
    pub(super) fn overlay(&self, name: &str, p: &mut [Option<Type>]) {
        for (i, slot) in p.iter_mut().enumerate() {
            if let Some(c) = self.class(name, i) {
                *slot = self.pooled[c].as_ref().map(|x| x.ty.clone());
            }
        }
    }

    /// For value `i` of event `name` in a class: the `emit` D-EMIT-MISMATCH
    /// names for it (the class's typing `emit`, or its earliest literal
    /// one), and whether this value is the one that `emit` typed it at.
    pub(super) fn pooled_rank(
        &self,
        state: &HashMap<String, EventTypes>,
        name: &str,
        i: usize,
    ) -> Option<(Rank, bool)> {
        let c = self.class(name, i)?;
        match &self.pooled[c] {
            Some(Pooled {
                rank, at: Some(at), ..
            }) => Some((*rank, at.0 == name && at.1 == i)),
            _ => {
                let first = self.members[c]
                    .iter()
                    .filter_map(|(e, i)| state.get(e).map(|t| (t, *i)))
                    .flat_map(|(t, i)| t.literals_at(i).map(|(r, _)| r))
                    .min()?;
                Some((first, false))
            }
        }
    }

    /// For value `i` of event `name` in a class typed by an `emit`: the
    /// literal `emit`s into any of the class's values before that one, in
    /// source order (review rv51 F7: a literal into a class the type does
    /// not hold is refused at the typed `emit`, the later one, as for one
    /// event), and the value that `emit` typed the class at.
    pub(super) fn early(
        &self,
        state: &HashMap<String, EventTypes>,
        name: &str,
        i: usize,
    ) -> Option<(Pos, Vec<Passed>)> {
        let c = self.class(name, i)?;
        let Some(Pooled {
            rank, at: Some(at), ..
        }) = &self.pooled[c]
        else {
            return None;
        };
        let mut early: Vec<Passed> = Vec::new();
        for (e, j) in &self.members[c] {
            if let Some(t) = state.get(e) {
                early.extend(t.literals_before(*j, *rank));
            }
        }
        // Stable: members are sorted, so ties of one `emit` keep an order.
        early.sort_by_key(|e| e.0);
        Some((at.clone(), early))
    }
}
