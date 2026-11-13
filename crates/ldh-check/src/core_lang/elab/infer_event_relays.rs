//! The relays among event payloads (04:30; rulings ▸ Sixty-seventh round
//! 1; design part 12 ▸ Inference that stays), read from the program before
//! the inference runs: per `emit`, which of its values read a binder of the
//! handler it stands in (followed through locals, infer_event_flow.rs), and
//! per event its earliest `emit`, whose count the event takes.
//!
//! A value that reads no binder (an outside `emit`'s, a literal, a typed
//! value) types its event's position from the start, and so does a cast at
//! the `emit`, which writes the type whatever it reads (rulings ▸
//! Sixty-sixth round 2); one that reads a binder, a relay (`on A(a) { emit
//! B(a) }`, `emit B([a, a])`), types it only when its binder is typed,
//! along the relays, and is then checked (infer_events.rs).

use std::collections::HashMap;

use ldh_ir::ast::{Origin, Span, Type};

use super::super::resolve::Slot;
use super::super::stmt::{Block, ItemBody, Program, StmtKind};
use super::super::tree::ExprKind;
use super::Names;
use super::infer_event_flow::Flows;
use super::infer_event_types::Rank;
use super::walk::{Seen, walk};

/// An `emit` in a handler that binds an event: per value, whether it reads
/// one of the handler's binders.
pub(super) struct Site {
    pub relays: Vec<bool>,
}

/// The program's relays and its events' first `emit`s.
#[derive(Default)]
pub(super) struct Relays {
    /// By `emit`, those in a handler that binds an event.
    pub sites: HashMap<Rank, Site>,
    /// Per event, the event each `emit` of it relays from: the event its
    /// handler binds, when the `emit` reads a binder of it; None for any
    /// other `emit` (infer_events_untyped.rs).
    pub emitted_in: HashMap<String, Vec<Option<String>>>,
    /// Per event, its earliest `emit` in source order (file, then offset)
    /// and how many values that `emit` passes: the event's count.
    pub first: HashMap<String, (Rank, usize)>,
    /// Per event, the most values any of its `emit`s passes: a handler
    /// binding more than that has binders no `emit` passes (review rv57 F3).
    pub widest: HashMap<String, usize>,
    /// Each handler that binds an event's payload (`on E(a, …)`): the
    /// event, and its name's origin in the trigger.
    pub handled: Vec<(String, Origin)>,
}

impl Relays {
    /// Reads `core`'s `emit`s, resolving names through `names`.
    pub(super) fn of(core: &Program<'_>, names: &Names) -> Relays {
        let mut r = Relays::default();
        for (fi, items) in core.files.iter().enumerate() {
            let file = fi as u32;
            for item in items {
                let start = item.origin.span.start;
                match &item.body {
                    ItemBody::Callable { body: Some(b), .. } | ItemBody::Test { script: b, .. } => {
                        r.body(file, b, None);
                    }
                    ItemBody::Owner {
                        handlers, script, ..
                    } => {
                        for h in handlers {
                            let Some(b) = &h.body else { continue };
                            let bound = super::infer_event_units::bound_event(h).map(|e| {
                                let words: Vec<_> =
                                    h.trigger.into_iter().flat_map(|t| t.words()).collect();
                                if let Some(w) = words.get(1) {
                                    let span = Span {
                                        start: w.token.start as u32,
                                        end: w.token.end() as u32,
                                    };
                                    r.handled.push((e.clone(), Origin { span, ..h.origin }));
                                }
                                let slots: Vec<Option<Slot>> = words
                                    .iter()
                                    .skip(2)
                                    .map(|w| {
                                        let (s, t) = (w.token.start as u32, w.token.end() as u32);
                                        names.binders.get(&(file, s, t)).copied()
                                    })
                                    .collect();
                                (e, Flows::of(b, slots, (file, start), names))
                            });
                            r.body(file, b, bound);
                        }
                        r.body(file, script, None);
                    }
                    _ => {}
                }
            }
        }
        r
    }

    /// Notes the `emit`s of block `b`, in a handler binding `bound` (its
    /// event and its locals' readings) or in another body.
    fn body(&mut self, file: u32, b: &Block<'_>, bound: Option<(String, Flows<'_>)>) {
        walk(b, false, |s| {
            let Seen::Stmt(s) = s else { return };
            let StmtKind::Emit {
                event: Some(e),
                args,
            } = &s.kind
            else {
                return;
            };
            let rank = (file, s.origin.span.start);
            let first = self
                .first
                .entry(e.text.to_owned())
                .or_insert((rank, args.len()));
            if rank < first.0 {
                *first = (rank, args.len());
            }
            let widest = self.widest.entry(e.text.to_owned()).or_default();
            *widest = (*widest).max(args.len());
            let Some((a, flows)) = &bound else {
                self.emitted_in
                    .entry(e.text.to_owned())
                    .or_default()
                    .push(None);
                return;
            };
            // A cast at an `emit` writes the payload's type (rulings ▸
            // Sixty-sixth round 2), whatever it reads: no relay.
            let relays: Vec<bool> = args
                .iter()
                .map(|arg| {
                    super::call_args::written_value(arg).is_some_and(|v| {
                        !matches!(v.kind, ExprKind::Cast(..)) && !flows.value(v).is_empty()
                    })
                })
                .collect();
            let any = relays.iter().any(|r| *r);
            self.emitted_in
                .entry(e.text.to_owned())
                .or_default()
                .push(any.then(|| a.clone()));
            self.sites.insert(rank, Site { relays });
        });
    }
}

/// Whether `outer` holds `inner` strictly inside it: an array, ring or
/// optional of it, at any depth.
pub(super) fn holds_inside(outer: &Type, inner: &Type) -> bool {
    let mut t = outer;
    while let Type::Optional(x) | Type::Array(x, _) | Type::Ring(x, _) = t {
        if **x == *inner {
            return true;
        }
        t = x;
    }
    false
}
