//! Each event's binder types (04 ▸ Events), read from every `emit` of the
//! program before the walk. Each value position of an event is typed on its
//! own, by the earliest `emit` in source order (file, then offset) that
//! passes as many values as the event's earliest `emit` and whose value at
//! that position has a known type, whatever its other values do; a literal
//! types nothing. The walk reads the `emit`s by the same rule
//! (events.rs `admit`), so a binder's type is the one D-EMIT-MISMATCH
//! names (review rv16 F1).
//!
//! An `emit`'s value can be another event's binder (`on A(x) { emit B(x) }`),
//! so the types are found by a worklist: each item that holds an `emit` is
//! typed once, then a handler that holds an `emit` is typed again whenever
//! an event it binds changes type. A position's type changes only to the
//! type of an earlier `emit` than the one that gave it, never back to
//! Unknown and never at the same `emit` (review rv17 F1-F3: a refusal at
//! one value once untyped the values after it, so the types could cycle
//! with no fixed point, and the pass gave up and cleared every event). Each
//! position therefore changes at most once per `emit` of its event and the
//! pass ends with no budget; in a legal program, where an `emit`'s typed
//! values never change type, each position changes once, from Unknown.
//! Each change costs its event's handlers one re-type each, and each
//! re-type costs its own `emit`s, never the event's others (review rv17
//! F4). The unit typed again is a handler, not its item, so a chain of
//! relays in one scene costs each link once (tests/event_binders.rs).

use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;

use ldh_syntax::ast::{Handler, Item, ItemKind, Node};
use ldh_syntax::{NodeKind, Parse};

use crate::check::{Checker, Output};
use crate::events::{RawEmit, Value};
use crate::symbols::Symbols;
use crate::tiles::TileIndex;
use crate::ty::Ty;

/// What is typed again: item `.0` of those that hold an `emit`, and its
/// handler `.1`, or [`WHOLE`] for all of it.
type Unit = (usize, usize);

/// The whole item, for a handler that is not one of an owner's own.
const WHOLE: usize = usize::MAX;

/// Where an `emit` stands in source order: its item, of those that hold an
/// `emit` (in file order, then item order), and its offset in its file.
type Rank = (usize, usize);

/// One event's binder types as the pass has them so far.
struct EventTypes {
    /// How many values the event's earliest `emit` passes. An `emit` of
    /// another count is D-EMIT-MISMATCH whole and types nothing.
    count: usize,
    /// Each value's type and the `emit` that gave it; None until an `emit`
    /// passes a value of known type there.
    values: Vec<Option<(Rank, Ty)>>,
}

impl EventTypes {
    fn new(count: usize) -> Self {
        EventTypes {
            count,
            values: vec![None; count],
        }
    }

    /// Records the `emit` at `rank`, passing `values`: each position it
    /// passes a known type at takes that type if no earlier `emit` gave
    /// one. Whether any position's type changed.
    fn record(&mut self, rank: Rank, values: &[Value]) -> bool {
        if values.len() != self.count {
            return false;
        }
        let mut changed = false;
        for (slot, v) in self.values.iter_mut().zip(values) {
            let Some(t) = v.typed() else { continue };
            // An earlier `emit`, or this one typed before, keeps the
            // position: a type moves only to an earlier `emit`'s.
            if slot.as_ref().is_some_and(|(r, _)| *r <= rank) {
                continue;
            }
            changed |= slot.as_ref().is_none_or(|(_, old)| old != t);
            *slot = Some((rank, t.clone()));
        }
        changed
    }

    /// The binders' types: Unknown where no `emit` typed the position.
    fn types(&self) -> Vec<Ty> {
        self.values
            .iter()
            .map(|v| v.as_ref().map_or(Ty::Unknown, |(_, t)| t.clone()))
            .collect()
    }
}

/// Each event's binder types, from every `emit` of the program, and the
/// most values any `emit` of it passes (events.rs ▸ extra_binders).
pub(crate) fn event_types<'a>(
    symbols: &Symbols<'a>,
    files: &'a [Parse],
    writes: &HashMap<&'a str, Vec<bool>>,
    consts: &crate::const_values::ConstValues<'a>,
) -> (HashMap<String, Vec<Ty>>, HashMap<String, usize>) {
    let mut items: Vec<(usize, Item<'a>)> = Vec::new();
    for (f, parse) in files.iter().enumerate() {
        for item in parse.file().items() {
            if holds_emit(Node::new(item.syntax(), item.source_text())) {
                items.push((f, item));
            }
        }
    }
    if items.is_empty() {
        return (HashMap::new(), HashMap::new());
    }
    let mut scratch = Output {
        raw_emits: Some(Vec::new()),
        ..Default::default()
    };
    // Each file's tile index, built by the first checker that needs it and
    // handed to every later one: each building its own walked the whole
    // file once per item typed (review rv18 F6).
    let tiles: Vec<std::cell::OnceCell<Rc<TileIndex<'a>>>> =
        files.iter().map(|_| std::cell::OnceCell::new()).collect();
    let retype = |scratch: &mut Output, (f, item): (usize, Item<'a>), h: Option<Handler<'a>>| {
        let mut checker = Checker::new(symbols, &files[f], f, scratch, writes, consts);
        if let Some(t) = tiles[f].get() {
            let _ = checker.tiles.set(Rc::clone(t));
        }
        match h {
            Some(h) => checker.owner_handler(&item, h),
            None => checker.item(&item),
        }
        if let Some(t) = checker.tiles.get() {
            tiles[f].get_or_init(|| Rc::clone(t));
        }
        scratch.diags.clear();
        let mut got = scratch.raw_emits.replace(Vec::new()).unwrap_or_default();
        got.sort_by_key(|e| e.offset);
        got
    };
    // Items in order, each one's `emit`s by offset: source order, so the
    // first `emit` of an event met is its earliest, which sets its count.
    let mut events: HashMap<String, EventTypes> = HashMap::new();
    let mut widest: HashMap<String, usize> = HashMap::new();
    for (i, &unit) in items.iter().enumerate() {
        for RawEmit {
            offset,
            event,
            values,
            ..
        } in retype(&mut scratch, unit, None)
        {
            let w = widest.entry(event.clone()).or_default();
            *w = (*w).max(values.len());
            events
                .entry(event)
                .or_insert_with(|| EventTypes::new(values.len()))
                .record((i, offset), &values);
        }
    }
    let Binders { units, handlers } = binders(&items);
    let mut queue: BTreeSet<Unit> = BTreeSet::new();
    for (event, types) in &events {
        scratch.event_types.insert(event.clone(), types.types());
        if types.values.iter().any(Option::is_some) {
            queue.extend(units.get(event.as_str()).into_iter().flatten());
        }
    }
    while let Some((i, k)) = queue.pop_first() {
        let handler = (k != WHOLE).then(|| handlers[&i][k]);
        for e in retype(&mut scratch, items[i], handler) {
            // The first pass met every `emit`, so its event is here.
            let Some(types) = events.get_mut(&e.event) else {
                continue;
            };
            if types.record((i, e.offset), &e.values) {
                queue.extend(units.get(e.event.as_str()).into_iter().flatten());
                scratch.event_types.insert(e.event, types.types());
            }
        }
    }
    (std::mem::take(&mut scratch.event_types), widest)
}

/// Whether `n` holds an `emit`.
fn holds_emit(n: Node<'_>) -> bool {
    n.node
        .descendants()
        .iter()
        .any(|d| d.kind == NodeKind::EmitStmt)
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
        // The owner's handlers' ranges, in source order, searched by
        // binary search: a scan per handler made an owner of n handlers
        // cost n squared (review rv17 F4).
        let ranges: Vec<(usize, usize)> = own.iter().map(|o| o.0.range()).collect();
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
            let k = ranges
                .partition_point(|(s, _)| *s <= start)
                .checked_sub(1)
                .filter(|&k| end <= ranges[k].1)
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
