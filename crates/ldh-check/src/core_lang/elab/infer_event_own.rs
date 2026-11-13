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
//!
//! An integer pair whose narrower run passes nothing (`a > 40000` under
//! `u8`) is asked once more one width up, `u32` after `u16` and `i32` after
//! `i16`, and the wider two runs count as the pair's: alike, the position
//! settles; different, the value follows its binder (`a + 40000`, a `u16`
//! and then a `u32`). A family's widest type, `u32`, `i32` or `px`, has no
//! width above it, so its answer where every narrower run of its family
//! passed nothing (`a > 70000`, `a > 200.5`) counts by itself where no
//! binder read as that type can have given it: literals, or a type with
//! that type nowhere in it (`w`, a `u16`), since a value typed by its
//! binder carries the binder's type (`a * 200.5` is a `px`, `[a * 200.5]`
//! an array of them, and a `v2` binder would make each a `v2`); such an
//! answer waits for step 2 (review rv63 F3: `a > 200.5`, `a > -200.5` and
//! `a > 40000` gave one answer in one pair and counted as nothing).
//!
//! A position left with one answer heard under one binder type alone, every
//! other run having passed nothing (`if a > 300 { g(a) } else { w }` with
//! `g` taking a `u16`, `if a > 200.5 { q } else { q }` with a `px` `q`), is
//! asked once more with the binders read as a `v2`, the one type outside
//! the pairs whose arithmetic a value typed by a fixed-point binder admits
//! (`a * 200.5`). Nothing there, and no binder type but the one admits the
//! value, so the answer is what it passes whatever its binder turns out to
//! be in a program that checks, and it counts by itself; an answer that
//! differs shows the value follows its binder, which waits for step 2
//! (review rv64a F1).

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

/// The width a pair is asked at when its narrower type passed nothing; None
/// for `px`, the widest fixed point.
const fn wider(t: Scalar) -> Option<Scalar> {
    match t {
        Scalar::U16 => Some(Scalar::U32),
        Scalar::I16 => Some(Scalar::I32),
        _ => None,
    }
}

/// What one quiet run of one handler passed, by its `emit`s' ranks.
type Run = HashMap<Rank, Vec<Cap>>;

impl Elab<'_, '_> {
    /// What each `emit` in the handlers `relaying` passes when its binders'
    /// types are each pair of [`PROBES`] in turn, by the `emit`'s rank: per
    /// position, the type both runs of the first agreeing pair gave, or the
    /// literals both passed, else what single answers agree on
    /// ([`Votes::verdict`]), else nothing. A handler runs under the next
    /// pair only while one of its relay positions is unsettled, and one
    /// width up only after a pair's narrower type passed nothing there, and
    /// as a `v2` once at the end only while it is still unsettled, so each
    /// runs at most nine times more and step 1 stays linear.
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
            let first = self.probe_runs(&pending, Type::Scalar(s));
            let second = self.probe_runs(&pending, Type::Scalar(t));
            let mut lone = Vec::new();
            for ((u, a), b) in pending.iter().zip(&first).zip(&second) {
                if vote_pair(&mut own, a, b, t) {
                    lone.push(*u);
                }
            }
            if let Some(up) = wider(t)
                && !lone.is_empty()
            {
                for run in self.probe_runs(&lone, Type::Scalar(up)) {
                    vote_wider(&mut own, &run, up);
                }
            }
            pending = pending
                .iter()
                .zip(&first)
                .filter(|(_, a)| self.relay_open(&own, a))
                .map(|(u, _)| *u)
                .collect();
        }
        if !pending.is_empty() && own.values().flatten().any(Votes::one_reading) {
            for run in self.probe_runs(&pending, Type::V2) {
                vote_vector(&mut own, &run);
            }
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
    fn probe_runs(&mut self, units: &[Unit], s: Type) -> Vec<Run> {
        let mut runs = Vec::with_capacity(units.len());
        for &u in units {
            if let Some(inf) = self.inferring.as_mut() {
                inf.assumed = Some(s.clone());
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

    /// Whether a relay position of the handler whose run was `a` is left
    /// unsettled in `own`.
    fn relay_open(&self, own: &HashMap<Rank, Vec<Votes>>, a: &Run) -> bool {
        a.keys().any(|rank| {
            let relays = self
                .inferring
                .as_ref()
                .and_then(|inf| inf.relays.sites.get(rank))
                .map_or(&[][..], |s| &s.relays[..]);
            own.get(rank).is_some_and(|votes| {
                votes
                    .iter()
                    .zip(relays)
                    .any(|(v, relay)| *relay && v.settled.is_none())
            })
        })
    }
}

/// Notes in `own` what one handler's two runs `a` and `b`, under the pair
/// of [`PROBES`] whose wider type is `t`, passed at each position not
/// settled yet. Whether a position's narrower run passed nothing under a
/// pair with a width up, so the handler runs one width up.
fn vote_pair(own: &mut HashMap<Rank, Vec<Votes>>, a: &Run, b: &Run, t: Scalar) -> bool {
    let mut lone = false;
    for (rank, xs) in a {
        let Some(ys) = b.get(rank) else { continue };
        let votes = own
            .entry(*rank)
            .or_insert_with(|| (0..xs.len()).map(|_| Votes::default()).collect());
        for (i, (x, y)) in xs.iter().zip(ys).enumerate() {
            let Some(v) = votes.get_mut(i) else { continue };
            lone |= v.pair(x, y, t);
        }
    }
    lone
}

/// Notes in `own` what one handler's run one width up, `up`, passed, at
/// each position whose pair's narrower run passed nothing.
fn vote_wider(own: &mut HashMap<Rank, Vec<Votes>>, run: &Run, up: Scalar) {
    for (rank, zs) in run {
        let Some(votes) = own.get_mut(rank) else {
            continue;
        };
        for (v, z) in votes.iter_mut().zip(zs) {
            v.wider(z, up);
        }
    }
}

/// Notes in `own` what one handler's run with its binders read as a `v2`
/// passed, at each position with one answer that does not count yet.
fn vote_vector(own: &mut HashMap<Rank, Vec<Votes>>, run: &Run) {
    for (rank, zs) in run {
        let Some(votes) = own.get_mut(rank) else {
            continue;
        };
        for (v, z) in votes.iter_mut().zip(zs) {
            v.vector(z);
        }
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
    /// What the current pair passed under its wider type where its narrower
    /// passed nothing (nothing too, if the wider did), waiting for the run
    /// one width up.
    waiting: Option<Cap>,
    /// Whether a lone answer under a family's widest type was heard that no
    /// binder read as that type can have given: it counts by itself.
    alone: bool,
}

impl Votes {
    /// Notes what one pair's two runs passed, `x` and `y`, `t` the pair's
    /// wider type. Whether the narrower run passed nothing under a pair
    /// with a width up to ask.
    fn pair(&mut self, x: &Cap, y: &Cap, t: Scalar) -> bool {
        self.waiting = None;
        if self.settled.is_some() {
            return false;
        }
        match (answer(x), answer(y)) {
            (Some(x), Some(y)) if same(x, y) => self.settled = Some(x.clone()),
            (Some(_), Some(_)) => self.split = true,
            (None, _) if wider(t).is_some() => {
                self.waiting = Some(y.clone());
                return true;
            }
            (None, Some(one)) => self.lone_widest(one, t),
            (Some(one), None) => self.single.push(one.clone()),
            (None, None) => {}
        }
        false
    }

    /// Notes what the run one width up, `up`, passed, `z`, after a pair
    /// whose narrower run passed nothing: beside the wider run's answer,
    /// alike settles the position and different shows the value follows
    /// its binder; with no such answer, `z` is the family's widest type's
    /// lone answer.
    fn wider(&mut self, z: &Cap, up: Scalar) {
        let Some(w) = self.waiting.take() else { return };
        match (answer(&w), answer(z)) {
            (Some(w), Some(z)) if same(z, w) => self.settled = Some(w.clone()),
            (Some(_), Some(_)) => self.split = true,
            (Some(w), None) => self.single.push(w.clone()),
            (None, Some(z)) => self.lone_widest(z, up),
            (None, None) => {}
        }
    }

    /// Notes `one`, the one answer of a family, heard under its widest type
    /// `t` alone: single, and counting by itself unless it carries `t`.
    fn lone_widest(&mut self, one: &Cap, t: Scalar) {
        self.alone |= !carries(one, t);
        self.single.push(one.clone());
    }

    /// Whether the position has one answer, heard under one binder type
    /// alone, that does not count by itself yet: whether the run with the
    /// binders read as a `v2` decides it.
    fn one_reading(&self) -> bool {
        self.settled.is_none() && !self.split && !self.alone && self.single.len() == 1
    }

    /// Notes what the run with the binders read as a `v2` passed, `z`, at
    /// a position of [`Votes::one_reading`]: nothing, and no binder type but
    /// the one it was heard under admits the value, so whatever the binder
    /// turns out to be in a program that passes, the value has that answer
    /// and it counts by itself; an answer, and the value follows its binder
    /// unless the answers are the same.
    fn vector(&mut self, z: &Cap) {
        if !self.one_reading() {
            return;
        }
        match answer(z) {
            None => self.alone = true,
            Some(z) if self.single.iter().all(|c| same(c, z)) => self.alone = true,
            Some(_) => self.split = true,
        }
    }

    /// What the position passes whatever its binders' types: the first
    /// agreeing pair's answer, else the single answers when they agree, no
    /// pair split, and there are two or more or one counts by itself, else
    /// nothing.
    fn verdict(self) -> Cap {
        if let Some(c) = self.settled {
            return c;
        }
        match self.single.split_first() {
            Some((first, rest))
                if !self.split
                    && (self.alone || !rest.is_empty())
                    && rest.iter().all(|c| same(c, first)) =>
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

/// Whether answer `c` is a type with `s` in it, as a value typed by a
/// binder read as `s` is: `s`, a `v2` for `px` (two of them), or an
/// optional, array or ring of one.
fn carries(c: &Cap, s: Scalar) -> bool {
    fn has(t: &Type, s: Scalar) -> bool {
        match t {
            Type::Scalar(x) => *x == s,
            Type::V2 => s == Scalar::Px,
            Type::Optional(e) | Type::Array(e, _) | Type::Ring(e, _) => has(e, s),
            _ => false,
        }
    }
    matches!(c, Cap::Typed(t) if has(t, s))
}
