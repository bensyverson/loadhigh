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
//! record, so a relay first run while its binder had a provisional type
//! (a later `emit`'s, or its literals') takes the binder's final one
//! (review rv48 F1). The values a cycle of plain relays joins are one class,
//! typed together, and a relay that builds a value from its own binder is
//! stopped at its `emit` (infer_event_relays.rs; review rv50 F1, F3, F5).
//! The work ends: an event's earliest `emit` only moves
//! earlier, so it resets at most once per `emit` of it; between resets a
//! position's `emit` only moves earlier, its literals type it at most once,
//! a record never goes back to untyped, and the type changes an `emit`
//! makes at its own place are capped (`EventTypes::record`, in
//! infer_event_types.rs, which holds one event's record; a backstop since
//! the classes and the self-building test, no program the reviews found
//! reaches it); every re-run
//! follows one of these finitely many changes. A binder still untyped
//! when its handler is elaborated contributes nothing, and is elaborated
//! again once its event is typed. The whole program is inferred before the
//! first body is elaborated loud, so the quiet bodies never stand on the
//! loud walk's stack (each would double its depth). A payload left with no
//! type that only relay cycles reach, or one the cap stopped, is
//! D-ANNOTATION-NEEDED at the event (infer_events_untyped.rs).

use std::collections::{BTreeSet, HashMap};

use ldh_ir::ast::{Origin, Type};

use super::super::stmt::{Block, Handler, ItemBody, StmtKind};
use super::super::tree::{Arg, Ident};
use super::infer_event_relays::{Reads, Relays, holds_inside};
use super::infer_event_types::{Cap, EmitLines, EventTypes, Rank, Recorded};
use super::walk::{Seen, walk};
use super::work::PendingIf;
use super::{Elab, Val};

/// A body holding an `emit`: item `item` of file `file`, and its handler
/// `handler`, or its script or callable body when None.
#[derive(Clone, Copy)]
struct Unit {
    file: u32,
    item: usize,
    handler: Option<usize>,
}

/// The inference in progress: what each event has so far, and what the
/// body being elaborated quietly passes to its `emit`s.
#[derive(Default)]
pub(crate) struct Inferring {
    state: HashMap<String, EventTypes>,
    captured: Vec<(Rank, String, Vec<Cap>)>,
    relays: Relays,
    /// Per event, the first value a relay built from its own binder, and
    /// that `emit` (infer_event_relays.rs).
    self_built: HashMap<String, (usize, Rank)>,
}

/// The bodies holding an `emit`, in the order of their first `emit`, and
/// by event, the handlers binding it and the bodies emitting it.
#[derive(Default)]
struct Units {
    all: Vec<Unit>,
    binds: HashMap<String, Vec<usize>>,
    emitters: HashMap<String, Vec<usize>>,
    /// How many `emit`s the program holds.
    emits: usize,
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
                for (rank, event, caps) in std::mem::take(&mut inf.captured) {
                    let types = inf
                        .state
                        .entry(event.clone())
                        .or_insert_with(|| EventTypes::new(rank, caps.len()));
                    match types.record(rank, &caps, units.emits) {
                        Recorded::Kept => {}
                        Recorded::Changed => changed.extend(each(&units.binds, &event)),
                        Recorded::Reset => {
                            queue.extend(each(&units.binds, &event));
                            queue.extend(each(&units.emitters, &event));
                        }
                    }
                    // A class's type is its values' (infer_event_relays.rs).
                    for c in inf.relays.repool(&inf.state, Some(&event), false) {
                        for e in inf.relays.member_events(c) {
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
            for c in inf.relays.repool(&inf.state, None, true) {
                for e in inf.relays.member_events(c) {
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
            for (i, value) in values.iter_mut().enumerate() {
                // A value in a class is typed by the class's `emit`.
                if let Some((r, own)) = inf.relays.pooled_rank(&inf.state, e, i) {
                    *value = r;
                    if !own {
                        typed_at[i] = None;
                        early[i].clear();
                    }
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
            };
            self.event_lines.insert(e.clone(), lines);
            let payload = inf.relays.payload(&inf.state, e).unwrap_or_default();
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
        let (bound, reads) = self
            .inferring
            .as_ref()
            .and_then(|inf| inf.relays.sites.get(&rank))
            .map(|s| (Some(s.bound.clone()), s.args.clone()))
            .unwrap_or_default();
        let mut caps = Vec::new();
        for (j, a) in args.iter().enumerate() {
            let read = reads.get(j).copied().unwrap_or_default();
            if let (Some(b), Reads::Bare(i)) = (&bound, read)
                && self
                    .inferring
                    .as_ref()
                    .is_some_and(|inf| inf.relays.same_class((b, i), (event, j)))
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
            if let (Cap::Typed(t), Some(b)) = (&cap, &bound)
                && read != Reads::Free
                && self.builds_from_binder(b, (event, j), t)
            {
                if let Some(inf) = self.inferring.as_mut() {
                    inf.self_built.entry(event.to_owned()).or_insert((j, rank));
                }
                cap = Cap::Nothing;
            }
            caps.push(cap);
        }
        if let Some(inf) = self.inferring.as_mut() {
            inf.captured.push((rank, event.to_owned(), caps));
        }
        true
    }

    /// Whether a value of type `t`, passed at value `to` by an `emit` in a
    /// handler of event `bound` that reads its binders, holds a binder's
    /// type strictly inside it where plain relays carry `to` back into that
    /// binder: no type is a fixed point (infer_event_relays.rs).
    fn builds_from_binder(&self, bound: &str, to: (&str, usize), t: &Type) -> bool {
        let Some(inf) = &self.inferring else {
            return false;
        };
        let payload = inf.relays.payload(&inf.state, bound).unwrap_or_default();
        payload.iter().enumerate().any(|(i, b)| {
            b.as_ref()
                .is_some_and(|b| holds_inside(t, b) && inf.relays.reaches(to, (bound, i)))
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
            Some(inf) => inf.relays.payload(&inf.state, name),
            None => self.events.get(name).cloned(),
        }
    }
}

/// The bodies of `core` holding an `emit`, in the order of their first
/// `emit` (file, then offset): an owner's script can hold an `emit` before
/// its handlers (review rv48 S1). Notes each event emitted in `named`.
fn units(core: &super::super::stmt::Program<'_>, named: &mut Vec<String>) -> Units {
    // (first emit, unit, the event a handler binds, the events emitted)
    let mut found: Vec<(Rank, Unit, Option<String>, Vec<String>)> = Vec::new();
    let mut emits = 0;
    for (fi, items) in core.files.iter().enumerate() {
        let file = fi as u32;
        for (ii, item) in items.iter().enumerate() {
            let mut add = |b: &Block<'_>, handler: Option<usize>, bound: Option<String>| {
                let mut events = Vec::new();
                if let Some(at) = first_emit(b, &mut events) {
                    emits += events.len();
                    let unit = Unit {
                        file,
                        item: ii,
                        handler,
                    };
                    found.push(((file, at), unit, bound, events));
                }
            };
            match &item.body {
                ItemBody::Callable { body: Some(b), .. } | ItemBody::Test { script: b, .. } => {
                    add(b, None, None);
                }
                ItemBody::Owner {
                    handlers, script, ..
                } => {
                    for (hi, h) in handlers.iter().enumerate() {
                        if let Some(b) = &h.body {
                            add(b, Some(hi), bound_event(h));
                        }
                    }
                    add(script, None, None);
                }
                _ => {}
            }
        }
    }
    found.sort_by_key(|f| f.0);
    let mut units = Units {
        emits,
        ..Units::default()
    };
    for (i, (_, unit, bound, events)) in found.into_iter().enumerate() {
        units.all.push(unit);
        if let Some(e) = bound {
            units.binds.entry(e).or_default().push(i);
        }
        for e in &events {
            let list = units.emitters.entry(e.clone()).or_default();
            if list.last() != Some(&i) {
                list.push(i);
            }
        }
        named.extend(events);
    }
    units
}

/// The offset of block `b`'s first `emit`, noting each event its `emit`s
/// name, one entry per `emit`.
fn first_emit(b: &Block<'_>, named: &mut Vec<String>) -> Option<u32> {
    let mut first = None;
    walk(b, false, |s| {
        if let Seen::Stmt(s) = s
            && let StmtKind::Emit { event: Some(e), .. } = &s.kind
        {
            named.push(e.text.to_owned());
            first = Some(first.map_or(s.origin.span.start, |f: u32| f.min(s.origin.span.start)));
        }
    });
    first
}

/// The event whose payload handler `h` binds (`on E(a, …)`): a binder
/// after the event's name, as handlers.rs reads them.
pub(super) fn bound_event(h: &Handler<'_>) -> Option<String> {
    let t = h.trigger?;
    let words: Vec<&str> = t.words().map(|w| w.text).collect();
    let binds = words.first() == Some(&"on") && words.len() > 2 && !words.contains(&"as");
    binds
        .then(|| words.get(1).map(|w| (*w).to_owned()))
        .flatten()
}
