//! The bodies of a program holding an `emit`, in the order the event
//! payload inference (infer_events.rs) first elaborates them, and by event
//! the handlers binding it and the bodies emitting it.

use std::collections::HashMap;

use super::super::stmt::{Block, Handler, ItemBody, StmtKind};
use super::infer_event_types::Rank;
use super::walk::{Seen, walk};

/// A body holding an `emit`: item `item` of file `file`, and its handler
/// `handler`, or its script or callable body when None.
#[derive(Clone, Copy)]
pub(super) struct Unit {
    pub file: u32,
    pub item: usize,
    pub handler: Option<usize>,
}

/// The bodies holding an `emit`, in the order of their first `emit`, and
/// by event, the handlers binding it and the bodies emitting it.
#[derive(Default)]
pub(super) struct Units {
    pub all: Vec<Unit>,
    pub binds: HashMap<String, Vec<usize>>,
    pub emitters: HashMap<String, Vec<usize>>,
    /// How many `emit`s the program holds.
    pub emits: usize,
}

/// The bodies of `core` holding an `emit`, in the order of their first
/// `emit` (file, then offset): an owner's script can hold an `emit` before
/// its handlers (review rv48 S1). Notes each event emitted in `named`.
pub(super) fn units(core: &super::super::stmt::Program<'_>, named: &mut Vec<String>) -> Units {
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
