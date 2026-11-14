//! Event payloads (design part 12 ▸ Inference that stays; 04:30, rulings
//! ▸ Sixty-seventh round 1): each event's binders type from its `emit`s,
//! found by `check` itself before the loud pass, which reads them as
//! written and checks every `emit` against them.
//!
//! The event's count is its earliest `emit`'s in source order (file, then
//! offset; infer_event_relays.rs). Each value position is typed once, in
//! two steps, and never re-typed:
//!
//! 1. By the `emit`s whose value there has a type of its own: one reading
//!    no binder of the handler it stands in (an outside `emit`, a cast at
//!    the `emit`), or a relay whose value is typed though its binders are
//!    not (`table[a]`, an `if` with typed arms, a typed local written from
//!    the binder; rulings ▸ Sixty-eighth round 2): the earliest in source
//!    order that passes as many values as the event's earliest `emit` and
//!    a typed value there. Every body holding an `emit` is elaborated
//!    quietly once, its binders untyped, for these, which also gives each
//!    `emit`'s literals, relays' included (review rv57 F1).
//! 2. Along the relays whose value is typed by its binder (`on A(a) {
//!    emit B(a) }`, `emit B(a + 1)`), breadth first from the positions step 1 typed: each
//!    round elaborates quietly the handlers of the events typed in the
//!    round before, and a relay whose value is then typed gives that type
//!    to its position if nothing has typed it yet, relays in source order
//!    within the round. A handler runs again only when its event gains a
//!    type, so at most once per value of its event: no worklist re-runs.
//! 3. A literal constrains nothing (04:30), so once no typed value can
//!    reach a position, one where literals were passed (by any `emit`)
//!    takes the smallest type holding them all, `u8` or `fx` by default
//!    (rulings ▸ Fifty-fourth round 7), and step 2 goes on from there.
//!
//! The loud pass then checks every `emit`, relays included, against the
//! types so assigned, a disagreement being D-EMIT-MISMATCH at that `emit`
//! (emit_values.rs). A position no step reaches is D-ANNOTATION-NEEDED at
//! the event (infer_events_untyped.rs), and so is a handler that binds the
//! values of an event no `emit` names (rulings ▸ Sixty-seventh round 5);
//! a handler's binder beyond the values its event's earliest `emit` passes
//! is D-ANNOTATION-NEEDED at the binder (handlers.rs; review rv57 F3).
//! The whole program is inferred before the first body is elaborated loud,
//! so the quiet bodies never stand on the loud walk's stack.

use std::collections::{BTreeSet, HashMap, HashSet};

use ldh_ir::ast::{Origin, Type};

use super::super::stmt::ItemBody;
use super::super::tree::{Arg, ExprKind, Ident};
use super::infer_event_relays::{Relays, holds_inside};
use super::infer_event_types::{Cap, Payload, Rank, Relayed};
use super::infer_event_units::{Unit, Units, units};
use super::work::PendingIf;
use super::{Elab, Val};

/// The inference in progress: what each event has so far, and what the
/// bodies elaborated quietly pass to their `emit`s.
#[derive(Default)]
pub(crate) struct Inferring {
    pub(super) relays: Relays,
    payloads: HashMap<String, Payload>,
    pub(super) captured: Vec<(Rank, String, Vec<Cap>)>,
    /// The events given literals at a position not typed yet, which step 3
    /// looks at (each once it types them, so the steps stay linear).
    literal: BTreeSet<String>,
    /// While step 1 looks for the relays whose value has a type of its own
    /// (infer_event_own.rs), the type every binder not typed yet reads.
    pub(super) assumed: Option<Type>,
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
        let relays = Relays::of(core, self.names);
        let payloads = relays
            .first
            .iter()
            .map(|(e, &(rank, count))| (e.clone(), Payload::new(rank, count)))
            .collect();
        self.inferring = Some(Box::new(Inferring {
            relays,
            payloads,
            ..Inferring::default()
        }));
        let mut frontier = self.typed_sources(&units);
        loop {
            while !frontier.is_empty() {
                frontier = self.along_relays(&units, &frontier);
            }
            frontier = self.by_literals();
            if frontier.is_empty() {
                break;
            }
        }
        let Some(inf) = self.inferring.as_ref() else {
            return;
        };
        let files = self.files;
        let line = |(f, at): Rank| files[f as usize].span(at as usize, at as usize).line;
        for (e, p) in &inf.payloads {
            let mut lines = p.lines(line);
            lines.widest = inf.relays.widest.get(e).copied().unwrap_or(0);
            self.event_lines.insert(e.clone(), lines);
            self.events.insert(e.clone(), p.types());
        }
        for e in named {
            self.events.entry(e).or_default();
        }
        let emitted_in = inf.relays.emitted_in.clone();
        let needy = self.needy_payloads(&emitted_in);
        let self_built = self.self_built(&units, &needy);
        let inf = self.inferring.take().unwrap_or_default();
        self.untyped_payloads(core, &needy, &emitted_in, &self_built);
        self.unnamed_handlers(&inf.relays.handled, &inf.relays.first);
    }

    /// Step 1: every body holding an `emit` once, its binders untyped; each
    /// position typed by the `emit`s whose value there reads no binder. The
    /// events given a type.
    fn typed_sources(&mut self, units: &Units) -> BTreeSet<String> {
        let mut relaying = Vec::new();
        for &u in &units.all {
            let before = self.inferring.as_ref().map_or(0, |i| i.captured.len());
            self.quiet_unit(u);
            if u.handler.is_some() && self.relays_captured_since(before) {
                relaying.push(u);
            }
        }
        let own = self.own_relay_values(&relaying);
        let mut typed = BTreeSet::new();
        let Some(inf) = self.inferring.as_mut() else {
            return typed;
        };
        let mut captured = std::mem::take(&mut inf.captured);
        captured.sort_by_key(|c| c.0);
        for (rank, event, mut caps) in captured {
            let relays = inf.relays.sites.get(&rank).map_or(&[][..], |s| &s.relays);
            if let Some(own) = own.get(&rank) {
                for (i, c) in caps.iter_mut().enumerate() {
                    if relays.get(i).copied().unwrap_or(false)
                        && !matches!(c, Cap::Typed(_))
                        && let Some(o) = own.get(i)
                    {
                        c.clone_from(o);
                    }
                }
            }
            if let Some(p) = inf.payloads.get_mut(&event)
                && p.source(rank, &caps, relays)
            {
                inf.literal.insert(event);
            }
        }
        for (e, p) in &mut inf.payloads {
            if p.settle_typed() {
                typed.insert(e.clone());
            }
        }
        typed
    }

    /// Whether an `emit` captured after the first `before` is a relay at
    /// some position.
    fn relays_captured_since(&self, before: usize) -> bool {
        self.inferring.as_ref().is_some_and(|inf| {
            inf.captured.get(before..).into_iter().flatten().any(|c| {
                inf.relays
                    .sites
                    .get(&c.0)
                    .is_some_and(|s| s.relays.contains(&true))
            })
        })
    }

    /// Each position no typed value reached, where literals were passed,
    /// typed by them all. The events given a type.
    fn by_literals(&mut self) -> BTreeSet<String> {
        let mut typed = BTreeSet::new();
        if let Some(inf) = self.inferring.as_mut() {
            for e in std::mem::take(&mut inf.literal) {
                if inf
                    .payloads
                    .get_mut(&e)
                    .is_some_and(Payload::settle_literals)
                {
                    typed.insert(e);
                }
            }
        }
        typed
    }

    /// Step 2, one round: the handlers of the events in `frontier` once,
    /// each relay then typed giving its type to a position nothing has
    /// typed yet, in source order. The events given a type.
    fn along_relays(&mut self, units: &Units, frontier: &BTreeSet<String>) -> BTreeSet<String> {
        let run: BTreeSet<usize> = frontier
            .iter()
            .flat_map(|e| units.binds.get(e).into_iter().flatten().copied())
            .collect();
        for u in run {
            self.quiet_unit(units.all[u]);
        }
        let mut typed = BTreeSet::new();
        let Some(inf) = self.inferring.as_mut() else {
            return typed;
        };
        let mut captured = std::mem::take(&mut inf.captured);
        captured.sort_by_key(|c| c.0);
        for (rank, event, caps) in captured {
            let Some(site) = inf.relays.sites.get(&rank) else {
                continue;
            };
            let Some(p) = inf.payloads.get_mut(&event) else {
                continue;
            };
            if caps.len() != p.count() {
                continue;
            }
            for (i, cap) in caps.iter().enumerate() {
                if !site.relays[i] {
                    continue;
                }
                match p.relay(i, rank, cap) {
                    Relayed::Typed => typed.insert(event.clone()),
                    Relayed::Literals => inf.literal.insert(event.clone()),
                    Relayed::Nothing => false,
                };
            }
        }
        typed
    }

    /// Per event of `needy`, a relay into it that builds its value from a
    /// binder of the same type (`on A(a) { emit A([a, a]) }`), which no
    /// cast at an `emit` types (rulings ▸ Sixty-sixth round 2): the
    /// position and the earliest such `emit`. Found by giving every
    /// untyped value of the needy events one type and elaborating their
    /// handlers once more.
    fn self_built(
        &mut self,
        units: &Units,
        needy: &HashSet<String>,
    ) -> HashMap<String, (usize, Rank)> {
        let mut found = HashMap::new();
        let assumed = Type::Scalar(ldh_tables::Scalar::U8);
        let mut at: HashMap<String, Vec<usize>> = HashMap::new();
        let Some(inf) = self.inferring.as_mut() else {
            return found;
        };
        let mut events: Vec<&String> = needy.iter().collect();
        events.sort();
        for e in events {
            if let Some(p) = inf.payloads.get_mut(e) {
                at.insert(e.clone(), p.assume(&assumed));
            }
        }
        let run: BTreeSet<usize> = at
            .keys()
            .flat_map(|e| units.binds.get(e).into_iter().flatten().copied())
            .collect();
        for u in run {
            self.quiet_unit(units.all[u]);
        }
        let Some(inf) = self.inferring.as_mut() else {
            return found;
        };
        let mut captured = std::mem::take(&mut inf.captured);
        captured.sort_by_key(|c| c.0);
        for (rank, event, caps) in captured {
            let (Some(site), Some(untyped)) = (inf.relays.sites.get(&rank), at.get(&event)) else {
                continue;
            };
            for &i in untyped {
                if site.relays.get(i).copied().unwrap_or(false)
                    && let Some(Cap::Typed(t)) = caps.get(i)
                    && holds_inside(t, &assumed)
                {
                    found.entry(event.clone()).or_insert((i, rank));
                }
            }
        }
        found
    }

    /// Elaborates `u` quietly, from a fresh frame, keeping what its `emit`s
    /// pass; the loud walk's state is kept aside meanwhile.
    pub(super) fn quiet_unit(&mut self, u: Unit) {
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
                    && self.callable_frame(item, name, params, sig).2.is_none()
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
        let caps: Vec<Cap> = args
            .iter()
            .map(|a| match super::call_args::written_value(a) {
                Some(e) => match self.synth(e) {
                    Val::Typed(t) => Cap::Typed(t.ty),
                    Val::Lit { lit, .. } => Cap::Literals(vec![lit]),
                    Val::Set(s) => Cap::Literals(s.values.clone()),
                    Val::Pending(p) => Cap::Literals(PendingIf::literals_of(&p.then, &p.otherwise)),
                    // A cast at an `emit` writes the payload's type, though
                    // what it casts is not typed (yet), or refused there
                    // (rulings ▸ Sixty-sixth round 2).
                    Val::Unknown { .. } => match &e.kind {
                        ExprKind::Cast(_, _, Some(t)) => self
                            .written_type(*t, e.origin)
                            .map_or(Cap::Nothing, Cap::Typed),
                        _ => Cap::Nothing,
                    },
                },
                None => Cap::Nothing,
            })
            .collect();
        if let Some(inf) = self.inferring.as_mut() {
            inf.captured
                .push(((at.file.0, at.span.start), event.to_owned(), caps));
        }
        true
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
            Some(inf) => inf.payloads.get(name).map(|p| match &inf.assumed {
                Some(t) => p
                    .types()
                    .into_iter()
                    .map(|a| a.or(Some(t.clone())))
                    .collect(),
                None => p.types(),
            }),
            None => self.events.get(name).cloned(),
        }
    }
}
