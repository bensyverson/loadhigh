//! Event payloads (design part 12 ▸ Inference that stays; 04:30, Revisions
//! 38 to 40 and 98): each event's binder types from its `emit`s, found by
//! `check` itself before the loud pass, which reads them as written.
//!
//! The event's count is its earliest `emit`'s in source order (file, then
//! offset). Each value position is typed on its own, by the earliest `emit`
//! that passes that many values and whose value there has a known type; a
//! literal types nothing, and a position no typed value reaches takes the
//! smallest type holding every literal passed there, `u8` or `fx` by
//! default (rulings ▸ Fifty-fourth round 7).
//!
//! An `emit`'s value can be another event's binder (`on A(x) { emit B(x) }`),
//! so the bodies holding an `emit` are elaborated quietly by a worklist,
//! as event_types.rs does with today's checker: each once, in the order of
//! their first `emit`, then a handler again whenever the event it binds
//! changes type (once the other work queued is done, so many changes
//! re-run it once), and every body emitting an event again when an earlier
//! `emit` of another count resets it. A re-run `emit` replaces its own
//! record, with another type, literals or nothing, so a relay first run
//! while its binder had a provisional type (a later `emit`'s, or its
//! literals') takes the binder's final one (review rv48 F1), and one whose
//! binder became Unknown hands its value to the next `emit` (rv51 F8). The
//! values a cycle of plain relays joins are one class, typed together, and
//! a relay that builds a value from its own binder is stopped at its
//! `emit` (infer_event_relays.rs; review rv50 F1, F3, F5), relays read
//! through locals and `if`s (infer_event_flow.rs; rv51 F1 to F3). A relay
//! the scan does not count as plain still re-types its event from its
//! binder each run, and a cycle of them fed two types rotated to the cap
//! as rv50 F5's did (`emit B(min(a, a))`; this said no program the reviews
//! found reaches the cap, and rv51 found one through a local): so a
//! position an `emit` re-types [`ROTATING`] times goes to the backstop,
//! which finds the event self-built where each change nests the old type
//! inside the new, and otherwise joins the position into one class with
//! the binders on a cycle with it (`Inferring::backstop`). A self-built
//! event's binders read Unknown from then on (rv51 F8). The work ends: an
//! event's earliest `emit` only moves earlier, so it resets at most once
//! per `emit` of it; between resets each `emit` replaces its own record a
//! capped number of times per position (`EventTypes::record`, in
//! infer_event_types.rs, which holds one event's records; the cap is above
//! the backstop's count, which joins or stops a rotating cycle first),
//! classes only join, an event becomes self-built once, and its literals
//! retype a position only after one of its records changed; every re-run
//! follows one of these finitely many changes. A binder still untyped
//! when its handler is elaborated contributes nothing, and is elaborated
//! again once its event is typed. The whole program is inferred before the
//! first body is elaborated loud, so the quiet bodies never stand on the
//! loud walk's stack (each would double its depth). A payload left with no
//! type that only relay cycles reach, or one a relay builds from its own
//! binder, is D-ANNOTATION-NEEDED at the event (infer_events_untyped.rs).

use std::collections::{BTreeSet, HashMap};

use ldh_ir::ast::{Origin, Type};

use super::super::stmt::ItemBody;
use super::super::tree::{Arg, Ident};
use super::infer_event_relays::{Reads, Relays, holds_inside};
use super::infer_event_types::{Cap, EmitLines, EventTypes, ROTATING, Rank, Recorded, Rotation};
use super::infer_event_units::{Unit, units};
use super::work::PendingIf;
use super::{Elab, Val};

/// The inference in progress: what each event has so far, and what the
/// body being elaborated quietly passes to its `emit`s.
#[derive(Default)]
pub(crate) struct Inferring {
    state: HashMap<String, EventTypes>,
    captured: Vec<(Rank, String, Vec<Cap>)>,
    relays: Relays,
    /// Per event, the first value a relay built from its own binder, and
    /// that `emit` (infer_event_relays.rs): its binders read Unknown from
    /// then on (part 12 Revision 15; review rv51 F8).
    self_built: HashMap<String, (usize, Rank)>,
    /// The events found self-built since the worklist last looked, whose
    /// handlers run again with their binders Unknown.
    newly: Vec<String>,
}

impl<'a> Elab<'a, '_> {
    /// Infers every event's payload types into [`Elab::events`], and the
    /// lines its mismatches name into [`Elab::event_lines`], and numbers
    /// the events by name.
    pub(super) fn infer_events(&mut self) {
        let Some(core) = self.core else { return };
        let mut named: Vec<String> = Vec::new();
        let units = units(core, &mut named);
        // Numbered first: a handler's trigger reads its event's id.
        named.extend(super::program_decls::handler_events(core));
        named.sort();
        named.dedup();
        self.event_ids = named
            .iter()
            .enumerate()
            .map(|(i, n)| (n.clone(), i as u32))
            .collect();
        self.inferring = Some(Box::new(Inferring {
            relays: Relays::of(core, self.names),
            ..Inferring::default()
        }));
        let mut queue: BTreeSet<usize> = (0..units.all.len()).collect();
        // The handlers of an event whose type changed wait until the queue
        // drains, so a type that changes many times before it settles
        // re-runs them once, not once per change (review rv49 F5: n changes
        // of one event re-ran its k handlers n·k times).
        let mut changed: BTreeSet<usize> = BTreeSet::new();
        let each = |m: &HashMap<String, Vec<usize>>, e: &str| -> Vec<usize> {
            m.get(e).cloned().unwrap_or_default()
        };
        loop {
            while let Some(u) = queue.pop_first().or_else(|| {
                queue = std::mem::take(&mut changed);
                queue.pop_first()
            }) {
                self.quiet_unit(units.all[u]);
                let Some(inf) = self.inferring.as_mut() else {
                    return;
                };
                for e in std::mem::take(&mut inf.newly) {
                    changed.extend(each(&units.binds, &e));
                }
                for (rank, event, caps) in std::mem::take(&mut inf.captured) {
                    let types = inf
                        .state
                        .entry(event.clone())
                        .or_insert_with(|| EventTypes::new(rank, caps.len()));
                    match types.record(rank, &caps, units.emits + ROTATING) {
                        Recorded::Kept => {}
                        Recorded::Changed => changed.extend(each(&units.binds, &event)),
                        Recorded::Reset => {
                            queue.extend(each(&units.binds, &event));
                            queue.extend(each(&units.emitters, &event));
                        }
                    }
                    let rotating = std::mem::take(&mut types.rotating);
                    for rot in rotating {
                        for e in inf.backstop(&event, rot) {
                            changed.extend(each(&units.binds, &e));
                        }
                    }
                    // A class's type is its values' (infer_event_classes.rs).
                    for c in inf.relays.classes.repool(&inf.state, Some(&event), false) {
                        for e in inf.relays.classes.member_events(c) {
                            changed.extend(each(&units.binds, e));
                        }
                    }
                }
            }
            let Some(inf) = self.inferring.as_mut() else {
                return;
            };
            for (event, types) in &mut inf.state {
                if types.by_literals() {
                    queue.extend(each(&units.binds, event));
                }
            }
            for c in inf.relays.classes.repool(&inf.state, None, true) {
                for e in inf.relays.classes.member_events(c) {
                    queue.extend(each(&units.binds, e));
                }
            }
            if queue.is_empty() {
                break;
            }
        }
        let inf = self.inferring.take().unwrap_or_default();
        let files = self.files;
        let line = |(f, at): Rank| files[f as usize].span(at as usize, at as usize).line;
        let mut capped = HashMap::new();
        for (e, t) in &inf.state {
            if let Some(c) = inf.self_built.get(e).copied().or(t.capped) {
                capped.insert(e.clone(), c);
            }
            let (count, mut values) = t.ranks();
            let (mut typed_at, mut early) = t.early_literals();
            let mut held = early.clone();
            let mut relayed = vec![None; values.len()];
            let classes = &inf.relays.classes;
            for (i, value) in values.iter_mut().enumerate() {
                // A value in a class is typed by the class's `emit`, which
                // refuses the literals before it into any of the class's
                // values, as one event's typed `emit` does (review rv51 F7).
                let Some((r, own)) = classes.pooled_rank(&inf.state, e, i) else {
                    continue;
                };
                *value = r;
                typed_at[i] = None;
                held[i].clear();
                early[i].clear();
                let Some((at, class_early)) = classes.early(&inf.state, e, i) else {
                    continue;
                };
                held[i] = t.literals_before(i, r);
                if own {
                    typed_at[i] = Some(r);
                    early[i] = class_early;
                } else if at.0 == *e {
                    // Typed by another value of one of its own `emit`s: that
                    // `emit` names the relay making the two one, not itself
                    // (review rv51 F4).
                    relayed[i] = inf.relays.relay_into(e, i).map(|rr| (r, line(rr)));
                }
            }
            let early = early
                .into_iter()
                .map(|v| v.into_iter().map(|(r, l)| (r, line(r), l)).collect())
                .collect();
            let lines = EmitLines {
                count: line(count),
                values: values.into_iter().map(line).collect(),
                typed_at,
                early,
                held,
                relayed,
            };
            self.event_lines.insert(e.clone(), lines);
            let payload = payload_of(&inf, e).unwrap_or_default();
            self.events.insert(e.clone(), payload);
        }
        for e in named {
            self.events.entry(e).or_default();
        }
        self.untyped_payloads(core, &inf.relays.emitted_in, &capped);
    }

    /// Elaborates `u` quietly, from a fresh frame, keeping what its `emit`s
    /// pass; the loud walk's state is kept aside meanwhile.
    fn quiet_unit(&mut self, u: Unit) {
        let Some(core) = self.core else { return };
        let Some(item) = core.files.get(u.file as usize).and_then(|f| f.get(u.item)) else {
            return;
        };
        let quiet = std::mem::replace(&mut self.quiet, true);
        let label = std::mem::take(&mut self.label);
        self.enter_item(u.file, item);
        let name = item.name.map_or("", |n| n.text);
        match (&item.body, u.handler) {
            (
                ItemBody::Callable {
                    params,
                    body: Some(b),
                    ..
                },
                _,
            ) => {
                if let Some(sig) = self.decls.syms.callable(name)
                    && self.callable_frame(item, name, params, sig).is_ok()
                {
                    let _ = self.body_block(b);
                }
            }
            (ItemBody::Owner { handlers, .. }, Some(h)) => {
                if self.owner_frame(item, name).is_some()
                    && let Some(h) = handlers.get(h)
                {
                    self.new_body(h.origin.span.start);
                    let _ = self.handler(h);
                }
            }
            (ItemBody::Owner { script, .. }, None) => {
                if self.owner_frame(item, name).is_some() {
                    self.new_body(item.origin.span.start);
                    let _ = self.body_block(script);
                }
            }
            (ItemBody::Test { scene, script }, _) => {
                self.test_frame(name, *scene);
                let _ = self.body_block(script);
            }
            _ => {}
        }
        self.quiet = quiet;
        self.label = label;
    }

    /// While inferring, `emit event(args)` at `at`: what each value gives,
    /// kept for the inference. Whether the inference is running.
    pub(super) fn capture_emit(&mut self, at: Origin, event: &str, args: &[Arg<'a>]) -> bool {
        if self.inferring.is_none() {
            return false;
        }
        let rank = (at.file.0, at.span.start);
        let (bound, reads, touched, back) = self
            .inferring
            .as_ref()
            .and_then(|inf| inf.relays.sites.get(&rank))
            .map(|s| {
                let site = (s.args.clone(), s.touched.clone(), s.back.clone());
                (Some(s.bound.clone()), site.0, site.1, site.2)
            })
            .unwrap_or_default();
        let in_class = |inf: &Inferring, j: usize| {
            bound.as_ref().is_some_and(|b| {
                touched
                    .get(j)
                    .into_iter()
                    .flatten()
                    .any(|k| inf.relays.classes.same((b, *k), (event, j)))
            })
        };
        let mut caps = Vec::new();
        for (j, a) in args.iter().enumerate() {
            let read = reads.get(j).copied().unwrap_or_default();
            if matches!(read, Reads::Bare(_))
                && self.inferring.as_ref().is_some_and(|inf| in_class(inf, j))
            {
                // A plain relay in its class's cycle types nothing.
                caps.push(Cap::Nothing);
                continue;
            }
            let mut cap = match super::call_args::written_value(a) {
                Some(e) => match self.synth(e) {
                    Val::Typed(t) => Cap::Typed(t.ty),
                    Val::Lit { lit, .. } => Cap::Literals(vec![lit]),
                    Val::Set(s) => Cap::Literals(s.values.clone()),
                    Val::Pending(p) => Cap::Literals(PendingIf::literals_of(&p.then, &p.otherwise)),
                    Val::Unknown { .. } => Cap::Nothing,
                },
                None => Cap::Nothing,
            };
            let backs = back.get(j).map_or(&[][..], Vec::as_slice);
            if let (Cap::Typed(t), Some(b)) = (&cap, &bound)
                && self.builds_from_binder(b, backs, t)
            {
                if let Some(inf) = self.inferring.as_mut()
                    && !inf.self_built.contains_key(event)
                {
                    inf.self_built.insert(event.to_owned(), (j, rank));
                    inf.newly.push(event.to_owned());
                }
                cap = Cap::Nothing;
            } else if read != Reads::Free
                && self.inferring.as_ref().is_some_and(|inf| in_class(inf, j))
            {
                // A relay of another kind into a class it reads from: a
                // cycle the backstop joined, typed as the class.
                cap = Cap::Nothing;
            }
            caps.push(cap);
        }
        if let Some(inf) = self.inferring.as_mut() {
            inf.captured.push((rank, event.to_owned(), caps));
        }
        true
    }

    /// Whether a value of type `t`, passed by an `emit` in a handler of
    /// event `bound` that reads its binders at positions `back`, which plain
    /// relays carry the value back into, holds one of those binders' types
    /// strictly inside it: no type is a fixed point (infer_event_relays.rs).
    fn builds_from_binder(&self, bound: &str, back: &[usize], t: &Type) -> bool {
        if back.is_empty() {
            return false;
        }
        let payload = self.event_payload(bound).unwrap_or_default();
        back.iter().any(|&i| {
            payload
                .get(i)
                .and_then(Option::as_ref)
                .is_some_and(|b| holds_inside(t, b))
        })
    }

    /// D-EMIT-MISMATCH's first wording at an `emit` of `event`, at `at`,
    /// that passes `count` values where the event's earliest `emit` passed
    /// another count (04:30); None when the counts agree.
    pub(super) fn emit_count(
        &mut self,
        at: Origin,
        event: Ident<'_>,
        count: usize,
    ) -> Option<super::Reported> {
        let first = self.events.get(event.text)?.len();
        let line = self.event_lines.get(event.text)?.count;
        if first == count {
            return None;
        }
        let values = |n: usize| match n {
            0 => "no values".to_owned(),
            1 => "1 value".to_owned(),
            n => format!("{n} values"),
        };
        let (count, first, line) = (values(count), values(first), line.to_string());
        let d = self.catalog(
            ldh_diag::Code::EmitMismatch,
            Origin {
                span: event.span,
                ..at
            },
            &[
                ("event", event.text),
                ("count", &count),
                ("line", &line),
                ("first", &first),
            ],
        );
        Some(self.report(d))
    }

    /// Event `name`'s payload types per value: None where nothing types
    /// one; while inferring, what the inference has so far.
    pub(super) fn event_payload(&self, name: &str) -> Option<Vec<Option<Type>>> {
        match &self.inferring {
            // A self-built event's binders read Unknown, so its provisional
            // type types nothing else (part 12 Revision 15; review rv51 F8).
            Some(inf) if inf.self_built.contains_key(name) => {
                inf.state.get(name).map(|t| vec![None; t.types().len()])
            }
            Some(inf) => payload_of(inf, name),
            None => self.events.get(name).cloned(),
        }
    }
}

/// Event `name`'s payload so far: its own, with each value in a class the
/// class's type.
fn payload_of(inf: &Inferring, name: &str) -> Option<Vec<Option<Type>>> {
    let mut p = inf.state.get(name)?.types();
    inf.relays.classes.overlay(name, &mut p);
    Some(p)
}

impl Inferring {
    /// The backstop (review rv51): position `rot.at` of `event` re-typed at
    /// `rot.rank`'s own place [`super::infer_event_types::ROTATING`] times.
    /// A value built deeper each time around has no fixed point, as a relay
    /// building from its own binder (the event is self-built); otherwise a
    /// relay the scan does not count as plain is rotating a cycle, as rv50
    /// F5's did, and the position is joined into one class with the binders
    /// the relay reads that lie on a cycle with it, so the class takes one
    /// type from outside it. A position no such binder reaches is fed by a
    /// rotating cycle elsewhere, which the backstop meets there. The events
    /// whose handlers run again.
    fn backstop(&mut self, event: &str, rot: Rotation) -> Vec<String> {
        if self.self_built.contains_key(event) {
            return Vec::new();
        }
        if rot.grows {
            self.self_built.insert(event.to_owned(), (rot.at, rot.rank));
            return vec![event.to_owned()];
        }
        let Some(site) = self.relays.sites.get(&rot.rank) else {
            return Vec::new();
        };
        let to = (event.to_owned(), rot.at);
        let mut ps = vec![to.clone()];
        for &k in site.touched.get(rot.at).into_iter().flatten() {
            let u = (site.bound.clone(), k);
            if self.relays.on_one_cycle(&u, &to) {
                ps.push(u);
            }
        }
        if ps.len() == 1 {
            return Vec::new();
        }
        let Some(c) = self.relays.classes.join(&ps) else {
            return Vec::new();
        };
        let mut events: Vec<String> = self
            .relays
            .classes
            .member_events(c)
            .map(str::to_owned)
            .collect();
        events.sort();
        events.dedup();
        events
    }
}
