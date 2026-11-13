//! Event payloads (design part 12 ▸ Inference that stays; 04:30, Revisions
//! 38 to 40 and 98): each event's binder types from its `emit`s, found by
//! `check` itself before the loud pass, which reads them as written.
//!
//! Each value position is typed on its own, by the earliest `emit` in
//! source order (file, then offset) that passes as many values as the
//! event's earliest `emit` and whose value there has a known type; a
//! literal types nothing, and a position no typed value reaches takes the
//! smallest type holding every literal passed there, `u8` or `fx` by
//! default (rulings ▸ Fifty-fourth round 7).
//!
//! An `emit`'s value can be another event's binder (`on A(x) { emit B(x) }`),
//! so the bodies holding an `emit` are elaborated quietly by a worklist,
//! as event_types.rs does with today's checker: each once in source order,
//! then a handler again whenever the event it binds changes type. A
//! position's type moves only to an earlier `emit`'s, so the work ends; a
//! binder still untyped when its handler is elaborated contributes nothing,
//! and is elaborated again once its event is typed. The whole program is
//! inferred before the first body is elaborated loud, so the quiet bodies
//! never stand on the loud walk's stack (each would double its depth).

use std::collections::{BTreeSet, HashMap};

use ldh_ir::ast::{Origin, Type};

use super::super::stmt::{Block, Handler, ItemBody, StmtKind};
use super::super::tree::Arg;
use super::if_expr::default_scalar;
use super::walk::{Seen, walk};
use super::work::PendingIf;
use super::{Elab, Lit, Val};

/// Where an `emit` stands: its file and offset.
type Rank = (u32, u32);

/// A body holding an `emit`: item `item` of file `file`, and its handler
/// `handler`, or its script or callable body when None.
#[derive(Clone, Copy)]
struct Unit {
    file: u32,
    item: usize,
    handler: Option<usize>,
}

/// What one `emit` passes at one position, as `check` gave it.
#[derive(Clone)]
pub(crate) enum Cap {
    Typed(Type),
    Literals(Vec<Lit>),
    Nothing,
}

/// One event as the inference has it so far.
struct EventTypes {
    count: usize,
    /// Each position's type and the `emit` that gave it; the literal
    /// fallback's rank is `(u32::MAX, u32::MAX)`, so any typed `emit`
    /// replaces it.
    values: Vec<Option<(Rank, Type)>>,
    /// The literals each `emit` of the event's count passed, by position.
    literals: Vec<HashMap<Rank, Vec<Lit>>>,
}

const LITERAL_RANK: Rank = (u32::MAX, u32::MAX);

impl EventTypes {
    fn new(count: usize) -> Self {
        EventTypes {
            count,
            values: vec![None; count],
            literals: vec![HashMap::new(); count],
        }
    }

    /// Records the `emit` at `rank`; whether any position's type changed.
    fn record(&mut self, rank: Rank, caps: &[Cap]) -> bool {
        if caps.len() != self.count {
            return false;
        }
        let mut changed = false;
        for (i, c) in caps.iter().enumerate() {
            match c {
                Cap::Typed(t) => {
                    let slot = &mut self.values[i];
                    if slot.as_ref().is_some_and(|(r, _)| *r <= rank) {
                        continue;
                    }
                    changed |= slot.as_ref().is_none_or(|(_, old)| old != t);
                    *slot = Some((rank, t.clone()));
                }
                Cap::Literals(l) => {
                    self.literals[i].insert(rank, l.clone());
                }
                Cap::Nothing => {}
            }
        }
        changed
    }

    /// Types each position no typed value reached by its literals;
    /// whether any changed.
    fn by_literals(&mut self) -> bool {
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

    fn types(&self) -> Vec<Option<Type>> {
        self.values
            .iter()
            .map(|v| v.as_ref().map(|(_, t)| t.clone()))
            .collect()
    }
}

/// The inference in progress: what each event has so far, and what the
/// body being elaborated quietly passes to its `emit`s.
#[derive(Default)]
pub(crate) struct Inferring {
    state: HashMap<String, EventTypes>,
    captured: Vec<(Rank, String, Vec<Cap>)>,
}

impl<'a> Elab<'a, '_> {
    /// Infers every event's payload types into [`Elab::events`] and numbers
    /// the events by name.
    pub(super) fn infer_events(&mut self) {
        let Some(core) = self.core else { return };
        let mut units = Vec::new();
        // For each event, the handler units that bind it.
        let mut binds: HashMap<String, Vec<usize>> = HashMap::new();
        let mut named: Vec<String> = Vec::new();
        for (fi, items) in core.files.iter().enumerate() {
            for (ii, item) in items.iter().enumerate() {
                let unit = |handler| Unit {
                    file: fi as u32,
                    item: ii,
                    handler,
                };
                match &item.body {
                    ItemBody::Callable { body: Some(b), .. } | ItemBody::Test { script: b, .. } => {
                        if holds_emit(b, &mut named) {
                            units.push(unit(None));
                        }
                    }
                    ItemBody::Owner {
                        handlers, script, ..
                    } => {
                        for (hi, h) in handlers.iter().enumerate() {
                            let event = bound_event(h);
                            if h.body.as_ref().is_some_and(|b| holds_emit(b, &mut named)) {
                                if let Some(e) = event {
                                    binds.entry(e).or_default().push(units.len());
                                }
                                units.push(unit(Some(hi)));
                            }
                        }
                        if holds_emit(script, &mut named) {
                            units.push(unit(None));
                        }
                    }
                    _ => {}
                }
            }
        }
        // Units in source order: each item's handlers precede its script
        // in units, and the handlers stand first in the source too.
        // Numbered first: a handler's trigger reads its event's id.
        named.extend(super::program_decls::handler_events(core));
        named.sort();
        named.dedup();
        self.event_ids = named
            .iter()
            .enumerate()
            .map(|(i, n)| (n.clone(), i as u32))
            .collect();
        self.inferring = Some(Box::default());
        let mut queue: BTreeSet<usize> = (0..units.len()).collect();
        loop {
            while let Some(u) = queue.pop_first() {
                self.quiet_unit(units[u]);
                let captured = self
                    .inferring
                    .as_mut()
                    .map(|i| std::mem::take(&mut i.captured))
                    .unwrap_or_default();
                let Some(inf) = self.inferring.as_mut() else {
                    return;
                };
                for (rank, event, caps) in captured {
                    let types = inf
                        .state
                        .entry(event.clone())
                        .or_insert_with(|| EventTypes::new(caps.len()));
                    if types.record(rank, &caps) {
                        queue.extend(binds.get(&event).into_iter().flatten());
                    }
                }
            }
            let Some(inf) = self.inferring.as_mut() else {
                return;
            };
            for (event, types) in &mut inf.state {
                if types.by_literals() {
                    queue.extend(binds.get(event).into_iter().flatten());
                }
            }
            if queue.is_empty() {
                break;
            }
        }
        let inf = self.inferring.take().unwrap_or_default();
        self.events = inf.state.into_iter().map(|(e, t)| (e, t.types())).collect();
        for e in named {
            self.events.entry(e).or_default();
        }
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
        let mut caps = Vec::new();
        for a in args {
            let cap = match super::call_args::written_value(a) {
                Some(e) => match self.synth(e) {
                    Val::Typed(t) => Cap::Typed(t.ty),
                    Val::Lit { lit, .. } => Cap::Literals(vec![lit]),
                    Val::Set(s) => Cap::Literals(s.values.clone()),
                    Val::Pending(p) => Cap::Literals(PendingIf::literals_of(&p.then, &p.otherwise)),
                    Val::Unknown { .. } => Cap::Nothing,
                },
                None => Cap::Nothing,
            };
            caps.push(cap);
        }
        if let Some(inf) = self.inferring.as_mut() {
            inf.captured
                .push(((at.file.0, at.span.start), event.to_owned(), caps));
        }
        true
    }

    /// Event `name`'s payload types per value: None where nothing types
    /// one; while inferring, what the inference has so far.
    pub(super) fn event_payload(&self, name: &str) -> Option<Vec<Option<Type>>> {
        match &self.inferring {
            Some(inf) => inf.state.get(name).map(EventTypes::types),
            None => self.events.get(name).cloned(),
        }
    }
}

/// Whether block `b` holds an `emit`, noting each event it names.
fn holds_emit(b: &Block<'_>, named: &mut Vec<String>) -> bool {
    let mut found = false;
    walk(b, false, |s| {
        if let Seen::Stmt(s) = s
            && let StmtKind::Emit { event: Some(e), .. } = &s.kind
        {
            named.push(e.text.to_owned());
            found = true;
        }
    });
    found
}

/// The event whose payload handler `h` binds (`on E(a, …)`): a binder
/// after the event's name, as handlers.rs reads them.
fn bound_event(h: &Handler<'_>) -> Option<String> {
    let t = h.trigger?;
    let words: Vec<&str> = t.words().map(|w| w.text).collect();
    let binds = words.first() == Some(&"on") && words.len() > 2 && !words.contains(&"as");
    binds
        .then(|| words.get(1).map(|w| (*w).to_owned()))
        .flatten()
}
