//! Each event's binder types (04 ▸ Events), read from every `emit` of the
//! program before the walk. An `emit`'s value can be another event's binder
//! (`on A(x) { emit B(x) }`), so the types are found to a fixed point: each
//! item that holds an `emit` is typed once, each event's types are its
//! `emit`s' replayed in the walk's order through `Checker::admit`, and a
//! handler that holds an `emit` is typed again whenever an event it binds
//! changes, until none does. The walk reads every `emit` with those types,
//! so a binder's type is the one D-EMIT-MISMATCH names (review rv16 F1).
//! The unit typed again is a handler, not its item, so a chain of relays in
//! one scene costs each link once (tests/event_binders.rs).

use std::collections::{BTreeSet, HashMap};

use ldh_syntax::ast::{Handler, Item, ItemKind, Node};
use ldh_syntax::{NodeKind, Parse};

use crate::check::{Checker, Output};
use crate::events::{EmitSig, RawEmit};
use crate::symbols::Symbols;
use crate::ty::Ty;

/// What is typed again: item `.0` of those that hold an `emit`, and its
/// handler `.1`, or [`WHOLE`] for all of it.
type Unit = (usize, usize);

/// The whole item, for a handler that is not one of an owner's own.
const WHOLE: usize = usize::MAX;

/// How many times, on average, each unit may be typed again. Types only
/// settle earlier in the walk as binders become known, so a program
/// settles in about one round per unit; a program whose types do not
/// settle within this many has every binder left Unknown, which the walk
/// reads as it reads any value the checker does not know, so the two still
/// never contradict each other.
const ROUNDS: usize = 8;

/// Each event's binder types, from every `emit` of the program.
pub(crate) fn event_types<'a>(
    symbols: &Symbols<'a>,
    files: &'a [Parse],
    writes: &HashMap<&'a str, Vec<bool>>,
) -> HashMap<String, Vec<Ty>> {
    let mut items: Vec<(usize, Item<'a>)> = Vec::new();
    for (f, parse) in files.iter().enumerate() {
        for item in parse.file().items() {
            if holds_emit(Node::new(item.syntax(), item.source_text())) {
                items.push((f, item));
            }
        }
    }
    let Some(&(first, _)) = items.first() else {
        return HashMap::new();
    };
    let mut judge_out = Output::default();
    let judge = Checker::new(symbols, &files[first], first, &mut judge_out, writes);
    let mut scratch = Output {
        raw_emits: Some(Vec::new()),
        ..Default::default()
    };
    let retype = |scratch: &mut Output, (f, item): (usize, Item<'a>), h: Option<Handler<'a>>| {
        let mut checker = Checker::new(symbols, &files[f], f, scratch, writes);
        match h {
            Some(h) => checker.owner_handler(&item, h),
            None => checker.item(&item),
        }
        scratch.diags.clear();
        scratch.raw_emits.replace(Vec::new()).unwrap_or_default()
    };
    let mut emits = Emits::default();
    for (i, &unit) in items.iter().enumerate() {
        let got = retype(&mut scratch, unit, None);
        emits.record(i, (0, usize::MAX), got);
    }
    for event in emits.by_item.keys() {
        scratch
            .event_types
            .insert(event.clone(), emits.merged(&judge, event));
    }
    let Binders { units, handlers } = binders(&items);
    let mut queue: BTreeSet<Unit> = BTreeSet::new();
    for (event, tys) in &scratch.event_types {
        if tys.iter().any(Ty::is_known) {
            queue.extend(units.get(event.as_str()).into_iter().flatten());
        }
    }
    let mut budget = ROUNDS * (units.values().map(Vec::len).sum::<usize>() + 1);
    while let Some((i, k)) = queue.pop_first() {
        if budget == 0 {
            scratch.event_types.clear();
            break;
        }
        budget -= 1;
        let handler = (k != WHOLE).then(|| handlers[&i][k]);
        let range = handler.map_or((0, usize::MAX), |h| {
            let (start, end) = h.0.range();
            (start, end + 1)
        });
        let got = retype(&mut scratch, items[i], handler);
        for event in emits.record(i, range, got) {
            let tys = emits.merged(&judge, &event);
            if scratch.event_types.get(&event) != Some(&tys) {
                queue.extend(units.get(event.as_str()).into_iter().flatten());
                scratch.event_types.insert(event, tys);
            }
        }
    }
    std::mem::take(&mut scratch.event_types)
}

/// Whether `n` holds an `emit`.
fn holds_emit(n: Node<'_>) -> bool {
    n.node
        .descendants()
        .iter()
        .any(|d| d.kind == NodeKind::EmitStmt)
}

/// Every `emit` the pass has typed, by event and then by item.
#[derive(Default)]
struct Emits {
    /// For each event, the items whose `emit`s of it were typed, in the
    /// walk's order, and those `emit`s in source order.
    by_item: HashMap<String, Vec<(usize, Vec<RawEmit>)>>,
}

impl Emits {
    /// Replaces item `i`'s `emit`s between offsets `range` with `got`, its
    /// `emit`s there as just typed, and gives the events they pass.
    fn record(&mut self, i: usize, (lo, hi): (usize, usize), got: Vec<RawEmit>) -> Vec<String> {
        let mut fresh: HashMap<String, Vec<RawEmit>> = HashMap::new();
        for e in got {
            fresh.entry(e.event.clone()).or_default().push(e);
        }
        let mut events = Vec::with_capacity(fresh.len());
        for (event, mut new) in fresh {
            new.sort_by_key(|e| e.offset);
            let items = self.by_item.entry(event.clone()).or_default();
            let at = match items.binary_search_by_key(&i, |(j, _)| *j) {
                Ok(at) => at,
                Err(at) => {
                    items.insert(at, (i, Vec::new()));
                    at
                }
            };
            let list = &mut items[at].1;
            let a = list.partition_point(|e| e.offset < lo);
            let b = list.partition_point(|e| e.offset < hi);
            list.splice(a..b, new);
            events.push(event);
        }
        events
    }

    /// `event`'s binder types: its `emit`s read in the walk's order, as the
    /// walk reads them.
    fn merged(&self, judge: &Checker<'_, '_>, event: &str) -> Vec<Ty> {
        let mut sig: Option<EmitSig> = None;
        for (_, list) in self.by_item.get(event).into_iter().flatten() {
            for e in list {
                judge.admit(&mut sig, &e.values, e.line);
            }
        }
        sig.map(|s| s.types()).unwrap_or_default()
    }
}

/// The units whose `emit`s can read an event's binders.
struct Binders<'a> {
    /// For each event, the units holding an `on Event(…)` handler with an
    /// `emit` in it.
    units: HashMap<&'a str, Vec<Unit>>,
    /// Each owner's own handlers, by item.
    handlers: HashMap<usize, Vec<Handler<'a>>>,
}

fn binders<'a>(items: &[(usize, Item<'a>)]) -> Binders<'a> {
    let mut units: HashMap<&'a str, Vec<Unit>> = HashMap::new();
    let mut handlers = HashMap::new();
    for (i, (_, item)) in items.iter().enumerate() {
        let own = match item.kind {
            ItemKind::Actor | ItemKind::Scene => item.handlers(),
            _ => Vec::new(),
        };
        let source = item.source_text();
        for n in item.syntax().descendants() {
            let node = Node::new(n, source);
            let Some(h) = Handler::cast(node) else {
                continue;
            };
            let Some(event) = bound_event(h) else {
                continue;
            };
            if !holds_emit(node) {
                continue;
            }
            let (start, end) = node.range();
            let k = own
                .iter()
                .position(|o| {
                    let (s, e) = o.0.range();
                    s <= start && end <= e
                })
                .unwrap_or(WHOLE);
            units.entry(event).or_default().push((i, k));
        }
        if !own.is_empty() {
            handlers.insert(i, own);
        }
    }
    Binders { units, handlers }
}

/// The event whose binders `on Event(…)` handler `h` binds, as items.rs
/// `handler` reads its trigger.
fn bound_event<'a>(h: Handler<'a>) -> Option<&'a str> {
    let t = h.trigger()?;
    let words = t.words();
    let binds = words.first().is_some_and(|w| w.text == "on")
        && t.0.has_token(ldh_syntax::TokenKind::LParen)
        && !words.iter().any(|w| w.text == "as");
    binds.then(|| words.get(1).map(|w| w.text)).flatten()
}
