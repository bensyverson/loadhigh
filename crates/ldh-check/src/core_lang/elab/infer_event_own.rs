//! Step 1's relays whose value has a type of its own (rulings ▸
//! Sixty-eighth round 2; infer_events.rs drives the steps): a relay's value
//! that reads a binder but whose type does not come from it (`table[a]`,
//! `if a > 0 { w } else { w }`, a typed local written from the binder)
//! types its position in step 1, as an outside typed `emit` does, and its
//! literals (`if a > 0 { 1 } else { 300 }`) count in step 3 with the rest
//! (review rv57 F1). A binder not typed yet reads Unknown, which poisons
//! whatever reads it, so in step 1 such a value is not typed at all. Its
//! handler is elaborated again with every untyped binder read as one type,
//! then as another of the same family and another width: a value typed
//! alike both times, or passing literals both times, has that of its own;
//! one that changes with the binder (`a`, `a + 1`, `[a, a]`) is typed by
//! it and waits for step 2.
//!
//! The first pair is unsigned. A value only a signed or fixed-point binder
//! allows (`a > -1`, `a > 0.25`) is refused under both, so a handler with
//! a relay position still open after a pair runs under the next (review
//! rv61 F1); a position keeps the first pair's answer that has one, so a
//! value the unsigned pair types is typed as it always was. A literal the
//! narrower type of a pair cannot hold (`a > -200` under `i8`, `a > 200.5`
//! under `fx`) leaves one answer in that pair; such single answers from two
//! pairs, so from two binder types, that agree count too, unless a pair
//! gave two answers that differ, which shows the value follows its binder.

use std::collections::HashMap;

use ldh_ir::ast::Type;
use ldh_tables::Scalar;

use super::Elab;
use super::infer_event_types::{Cap, Rank};
use super::infer_event_units::Unit;

/// The pairs of types an untyped binder is read as, in turn: two widths of
/// one family each, so a value typed by its binder's width is told from
/// one typed by its own, and the families a value can need its binder in.
const PROBES: [[Scalar; 2]; 3] = [
    [Scalar::U8, Scalar::U16],
    [Scalar::I8, Scalar::I16],
    [Scalar::Fx, Scalar::Px],
];

/// What one quiet run of one handler passed, by its `emit`s' ranks.
type Run = HashMap<Rank, Vec<Cap>>;

impl Elab<'_, '_> {
    /// What each `emit` in the handlers `relaying` passes when its binders'
    /// types are each pair of [`PROBES`] in turn, by the `emit`'s rank: per
    /// position, the type both runs of the first agreeing pair gave, or the
    /// literals both passed, else what single answers agree on
    /// ([`Votes::verdict`]), else nothing. A handler runs under the next
    /// pair only while one of its relay positions is unsettled, so each
    /// runs at most six times more and step 1 stays linear.
    pub(super) fn own_relay_values(&mut self, relaying: &[Unit]) -> HashMap<Rank, Vec<Cap>> {
        let mut own: HashMap<Rank, Vec<Votes>> = HashMap::new();
        let Some(inf) = self.inferring.as_mut() else {
            return HashMap::new();
        };
        let kept = std::mem::take(&mut inf.captured);
        let mut pending: Vec<Unit> = relaying.to_vec();
        for [s, t] in PROBES {
            if pending.is_empty() {
                break;
            }
            let first = self.probe_runs(&pending, s);
            let second = self.probe_runs(&pending, t);
            let mut open = Vec::new();
            for ((u, a), b) in pending.iter().zip(&first).zip(&second) {
                if self.settle_own(&mut own, a, b) {
                    open.push(*u);
                }
            }
            pending = open;
        }
        if let Some(inf) = self.inferring.as_mut() {
            inf.assumed = None;
            inf.captured = kept;
        }
        own.into_iter()
            .map(|(rank, votes)| (rank, votes.into_iter().map(Votes::verdict).collect()))
            .collect()
    }

    /// Each handler of `units` elaborated quietly with every untyped binder
    /// read as `s`: what each one's `emit`s passed.
    fn probe_runs(&mut self, units: &[Unit], s: Scalar) -> Vec<Run> {
        let mut runs = Vec::with_capacity(units.len());
        for &u in units {
            if let Some(inf) = self.inferring.as_mut() {
                inf.assumed = Some(Type::Scalar(s));
            }
            self.quiet_unit(u);
            let caps = self
                .inferring
                .as_mut()
                .map(|inf| std::mem::take(&mut inf.captured))
                .unwrap_or_default();
            runs.push(caps.into_iter().map(|(r, _, c)| (r, c)).collect());
        }
        runs
    }

    /// Notes in `own` what one handler's two runs `a` and `b`, under one
    /// pair of [`PROBES`], passed at each position not settled yet. Whether
    /// a relay position of the handler is left unsettled.
    fn settle_own(&self, own: &mut HashMap<Rank, Vec<Votes>>, a: &Run, b: &Run) -> bool {
        let mut open = false;
        for (rank, xs) in a {
            let Some(ys) = b.get(rank) else { continue };
            let relays = self
                .inferring
                .as_ref()
                .and_then(|inf| inf.relays.sites.get(rank))
                .map_or(&[][..], |s| &s.relays[..]);
            let votes = own
                .entry(*rank)
                .or_insert_with(|| (0..xs.len()).map(|_| Votes::default()).collect());
            for (i, (x, y)) in xs.iter().zip(ys).enumerate() {
                let Some(v) = votes.get_mut(i) else { continue };
                v.pair(x, y);
                open |= v.settled.is_none() && relays.get(i).copied().unwrap_or(false);
            }
        }
        open
    }
}

/// What one position passed under the pairs of [`PROBES`] run so far.
#[derive(Default)]
struct Votes {
    /// The answer of the first pair whose two runs agreed.
    settled: Option<Cap>,
    /// The one answer of each pair that gave only one.
    single: Vec<Cap>,
    /// Whether a pair gave two answers that differ: the value follows its
    /// binder.
    split: bool,
}

impl Votes {
    /// Notes what one pair's two runs passed, `x` and `y`.
    fn pair(&mut self, x: &Cap, y: &Cap) {
        if self.settled.is_some() {
            return;
        }
        match (answer(x), answer(y)) {
            (Some(x), Some(y)) if same(x, y) => self.settled = Some(x.clone()),
            (Some(_), Some(_)) => self.split = true,
            (Some(one), None) | (None, Some(one)) => self.single.push(one.clone()),
            (None, None) => {}
        }
    }

    /// What the position passes whatever its binders' types: the first
    /// agreeing pair's answer, else the single answers of two pairs or more
    /// when they agree and no pair split, else nothing.
    fn verdict(self) -> Cap {
        if let Some(c) = self.settled {
            return c;
        }
        match self.single.split_first() {
            Some((first, rest))
                if !self.split && !rest.is_empty() && rest.iter().all(|c| same(c, first)) =>
            {
                first.clone()
            }
            _ => Cap::Nothing,
        }
    }
}

/// `c` where it is an answer: a type or literals, not nothing.
fn answer(c: &Cap) -> Option<&Cap> {
    (!matches!(c, Cap::Nothing)).then_some(c)
}

/// Whether two answers are the same type or the same literals.
fn same(a: &Cap, b: &Cap) -> bool {
    match (a, b) {
        (Cap::Typed(x), Cap::Typed(y)) => x == y,
        (Cap::Literals(x), Cap::Literals(y)) => x == y,
        _ => false,
    }
}
