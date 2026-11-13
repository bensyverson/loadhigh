//! Event payloads the inference cannot type (rulings ▸ Sixty-fifth round 2;
//! 04:30, Revision 108): a payload no `emit` outside a relay cycle types,
//! and one a relay builds from its own binder (`on A(a) { emit A([a, a]) }`,
//! which infer_events.rs's cap stops), are D-ANNOTATION-NEEDED once at the
//! event, at its earliest `emit` in source order, as a literal-only local no
//! use types is at its declaration. Nothing else is said of them: their
//! binders read Unknown and their `emit`s check no value, each already
//! reported.

use std::collections::{HashMap, HashSet};

use ldh_diag::Code;
use ldh_ir::ast::Origin;

use super::super::stmt::{Block, ItemBody, Program, StmtKind};
use super::super::tree::Ident;
use super::infer_events::Rank;
use super::walk::{Seen, walk};
use super::{Elab, Reported};

/// One `emit` of an event the inference cannot type: where it stands, its
/// event's name token, and its values' text.
struct Emit {
    rank: Rank,
    at: Origin,
    values: Vec<String>,
}

impl<'a> Elab<'a, '_> {
    /// Reports each event whose payload the inference left untyped where
    /// only relay cycles reach it, or stopped at the cap (`capped`: the
    /// position and the `emit` the cap refused), and notes it in
    /// [`Elab::untyped_events`]. `emitted_in` gives, per event, the event
    /// each body emitting it binds (None for a body binding none).
    pub(super) fn untyped_payloads(
        &mut self,
        core: &Program<'a>,
        emitted_in: &HashMap<String, Vec<Option<String>>>,
        capped: &HashMap<String, (usize, Rank)>,
    ) {
        let mut needy: HashSet<String> = self
            .events
            .iter()
            .filter(|(e, p)| capped.contains_key(*e) || p.iter().any(Option::is_none))
            .map(|(e, _)| e.clone())
            .collect();
        // An untyped payload is the language's open question only where
        // every body emitting it is a handler of another such event: an
        // `emit` anywhere else that typed nothing was refused already.
        // A worklist over the relays, each followed once: an event leaves
        // the set when a body emitting it is no handler of an event still
        // in it (or no body emits it), and the events relayed from it are
        // then looked at again.
        let mut relayed_into: HashMap<&str, Vec<&str>> = HashMap::new();
        let mut queue: Vec<&str> = Vec::new();
        for e in &needy {
            let bs = emitted_in.get(e).map_or(&[][..], Vec::as_slice);
            let mut outside = bs.is_empty();
            for b in bs {
                match b {
                    Some(b) if needy.contains(b) => {
                        relayed_into.entry(b.as_str()).or_default().push(e.as_str());
                    }
                    _ => outside = true,
                }
            }
            if outside && !capped.contains_key(e) {
                queue.push(e.as_str());
            }
        }
        let mut dropped: HashSet<&str> = HashSet::new();
        while let Some(e) = queue.pop() {
            if !dropped.insert(e) {
                continue;
            }
            for d in relayed_into.get(e).into_iter().flatten() {
                if !capped.contains_key(*d) && !dropped.contains(d) {
                    queue.push(d);
                }
            }
        }
        let dropped: Vec<String> = dropped.into_iter().map(str::to_owned).collect();
        for e in dropped {
            needy.remove(&e);
        }
        if needy.is_empty() {
            return;
        }
        let emits = self.emits_of(core, &needy);
        let mut names: Vec<String> = needy.into_iter().collect();
        names.sort();
        for e in names {
            let position = match capped.get(&e) {
                Some(&(i, _)) => i,
                None => self.events[&e]
                    .iter()
                    .position(Option::is_none)
                    .unwrap_or(0),
            };
            if let Some(slot) = self.events.get_mut(&e).and_then(|p| p.get_mut(position)) {
                *slot = None;
            }
            if let Some(list) = emits.get(&e) {
                self.untyped_payload(&e, position, list, capped.get(&e).map(|c| c.1));
            }
            self.untyped_events.insert(e);
        }
    }

    /// D-ANNOTATION-NEEDED at event `event`'s earliest `emit` (of `emits`,
    /// in source order), for its value at `position`; `capped` is the
    /// `emit` that builds the value from its own binder, if that is why.
    fn untyped_payload(
        &mut self,
        event: &str,
        position: usize,
        emits: &[Emit],
        capped: Option<Rank>,
    ) {
        let Some(first) = emits.first() else { return };
        let count = first.values.len();
        let value = if count > 1 {
            format!("its value {}", position + 1)
        } else {
            "its value".to_owned()
        };
        let why = match capped {
            Some(rank) => {
                let (f, at) = rank;
                let line = self.files[f as usize].span(at as usize, at as usize).line;
                format!(
                    "the emit at :{line} builds {value} from its own binder, so no one type holds it"
                )
            }
            None => format!("no emit outside a relay cycle gives {value} a type"),
        };
        // The example casts the value of an `emit` the cap did not stop.
        let shown = emits
            .iter()
            .find(|m| Some(m.rank) != capped && m.values.len() == count)
            .unwrap_or(first);
        let values: Vec<String> = shown
            .values
            .iter()
            .enumerate()
            .map(|(i, v)| {
                if i == position {
                    format!("{v} as T")
                } else {
                    v.clone()
                }
            })
            .collect();
        let example = format!("emit {event}({})", values.join(", "));
        let d = self.catalog(
            Code::AnnotationNeeded,
            first.at,
            &[("name", event), ("why", &why), ("example", &example)],
        );
        self.report(d);
    }

    /// Every `emit` of the events in `events`, by event, in source order.
    fn emits_of(&self, core: &Program<'a>, events: &HashSet<String>) -> HashMap<String, Vec<Emit>> {
        let mut out: HashMap<String, Vec<Emit>> = HashMap::new();
        for (fi, items) in core.files.iter().enumerate() {
            let file = fi as u32;
            for item in items {
                let mut blocks: Vec<&Block<'a>> = Vec::new();
                match &item.body {
                    ItemBody::Callable { body: Some(b), .. } | ItemBody::Test { script: b, .. } => {
                        blocks.push(b);
                    }
                    ItemBody::Owner {
                        handlers, script, ..
                    } => {
                        blocks.extend(handlers.iter().filter_map(|h| h.body.as_ref()));
                        blocks.push(script);
                    }
                    _ => {}
                }
                for b in blocks {
                    walk(b, false, |s| {
                        if let Seen::Stmt(s) = s
                            && let StmtKind::Emit {
                                event: Some(e),
                                args,
                            } = &s.kind
                            && events.contains(e.text)
                        {
                            let values = args
                                .iter()
                                .map(|a| {
                                    super::call_args::written_value(a)
                                        .map_or("…", |v| self.text(v.origin))
                                        .to_owned()
                                })
                                .collect();
                            out.entry(e.text.to_owned()).or_default().push(Emit {
                                rank: (file, s.origin.span.start),
                                at: Origin {
                                    span: e.span,
                                    ..s.origin
                                },
                                values,
                            });
                        }
                    });
                }
            }
        }
        for list in out.values_mut() {
            list.sort_by_key(|m| m.rank);
        }
        out
    }

    /// `binders`, of a handler on an event in [`Elab::untyped_events`]:
    /// each reads Unknown in the body, already reported at the event.
    pub(super) fn untyped_binders(&mut self, binders: &[Ident<'a>]) -> Reported {
        for b in binders {
            if let Some(s) = self.binder_slot(*b) {
                self.frame.untyped.insert(s);
            }
        }
        Reported::issued()
    }
}
