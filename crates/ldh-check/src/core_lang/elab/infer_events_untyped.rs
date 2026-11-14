//! Event payloads the inference cannot type (rulings ▸ Sixty-fifth round 2,
//! Sixty-sixth round 2, Sixty-seventh rounds 1 and 5; 04:30, Revisions 108,
//! 109, 114 and 115): a payload no `emit` that reads no binder types and no
//! relay reaches from one (a relay cycle, or a chain out of one), one
//! relayed only from a handler of an event no `emit` names (`on X(x) {
//! emit B(x) }`, which never runs), and one only a relay that builds its
//! value from its own binder reaches (`on A(a) { emit A([a, a]) }`), are
//! D-ANNOTATION-NEEDED once at the event, at its earliest `emit` in source
//! order, as a literal-only local no use types is at its declaration.
//! Events stay undeclared, so the remedy casts a value at an `emit`, except
//! for the self-building relay, where no cast helps and the remedy says to
//! restructure the relay. Nothing else is said of them: their binders read
//! Unknown and their `emit`s check no value, each already reported. A
//! handler that binds the values of an event no `emit` names is
//! D-ANNOTATION-NEEDED at its event's name, and a binder beyond the values
//! any `emit` of its event passes at the binder (Revision 119).

use std::collections::{HashMap, HashSet};

use ldh_diag::Code;
use ldh_ir::ast::Origin;

use super::super::stmt::{Block, ItemBody, Program, StmtKind};
use super::super::tree::{Expr, ExprKind, Ident};
use super::infer_event_types::Rank;
use super::walk::walk;
use super::{Elab, Reported};

/// One `emit` of an event the inference cannot type: where it stands, its
/// event's name token, and its values' text.
struct Emit {
    rank: Rank,
    at: Origin,
    values: Vec<String>,
}

/// Why an event's payload has no type.
enum Untyped {
    /// Only relay cycles reach it, or relays out of one.
    Cycle,
    /// Only handlers of this event, which no `emit` names, emit it.
    FromUnnamed(String),
    /// The `emit` here builds it from its own binder (no fixed point).
    SelfBuilt(Rank),
}

impl<'a> Elab<'a, '_> {
    /// A read of a handler's binder on an event no `emit` types: Unknown
    /// after that event's D-ANNOTATION-NEEDED, which silences what would
    /// follow (part 12 ▸ Unknown is poison).
    #[inline(never)]
    pub(super) fn untyped_poisoned(&self, res: super::super::resolve::Res) -> Option<Reported> {
        use super::super::resolve::Res;
        let (Res::Local(s) | Res::Temp(s)) = res else {
            return None;
        };
        self.frame.untyped.contains(&s).then(Reported::issued)
    }

    /// The events whose payload the inference left untyped where only relay
    /// cycles, or handlers of events no `emit` names, reach it: each needs
    /// a written type. Every other event left untyped was left so by an
    /// `emit` refused for another reason, and is noted in
    /// [`Elab::untyped_events`], unreported. `emitted_in` gives, per event,
    /// the event each body emitting it binds (None for a body binding none).
    pub(super) fn needy_payloads(
        &mut self,
        emitted_in: &HashMap<String, Vec<Option<String>>>,
    ) -> HashSet<String> {
        let mut needy: HashSet<String> = self
            .events
            .iter()
            .filter(|(_, p)| p.iter().any(Option::is_none))
            .map(|(e, _)| e.clone())
            .collect();
        // An untyped payload needs a written type only where every body
        // emitting it is a handler of another such event, or of an event
        // no `emit` names: an `emit` anywhere else that typed nothing was
        // refused already.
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
                    // Its handler never runs, and its binders type nothing
                    // (leaf 3771tG).
                    Some(b) if !emitted_in.contains_key(b) => {}
                    _ => outside = true,
                }
            }
            if outside {
                queue.push(e.as_str());
            }
        }
        let mut dropped: HashSet<&str> = HashSet::new();
        while let Some(e) = queue.pop() {
            if !dropped.insert(e) {
                continue;
            }
            for d in relayed_into.get(e).into_iter().flatten() {
                if !dropped.contains(d) {
                    queue.push(d);
                }
            }
        }
        let dropped: Vec<String> = dropped.into_iter().map(str::to_owned).collect();
        for e in dropped {
            needy.remove(&e);
            // Left untyped by an `emit` refused for another reason: that
            // refusal's alone (04:30), so its binders read Unknown and its
            // `emit`s check no value, unreported (review rv50 F2, F4).
            self.untyped_events.insert(e);
        }
        needy
    }

    /// Reports each event of `needy` (its payload needs a written type) and
    /// notes it in [`Elab::untyped_events`]; `self_built` gives, per event
    /// only a relay building its value from its own binder reaches, the
    /// position and that `emit`.
    pub(super) fn untyped_payloads(
        &mut self,
        core: &Program<'a>,
        needy: &HashSet<String>,
        emitted_in: &HashMap<String, Vec<Option<String>>>,
        self_built: &HashMap<String, (usize, Rank)>,
    ) {
        if needy.is_empty() {
            return;
        }
        let emits = self.emits_of(core, needy);
        let roots = unnamed_roots(needy, emitted_in);
        let mut names: Vec<&String> = needy.iter().collect();
        names.sort();
        for e in names {
            let position = match self_built.get(e) {
                Some(&(i, _)) => i,
                None => self.events[e].iter().position(Option::is_none).unwrap_or(0),
            };
            if let Some(list) = emits.get(e) {
                let why = match self_built.get(e) {
                    Some(&(_, rank)) => Untyped::SelfBuilt(rank),
                    None => roots
                        .get(e)
                        .cloned()
                        .map_or(Untyped::Cycle, Untyped::FromUnnamed),
                };
                self.untyped_payload(e, position, list, why);
            }
            self.untyped_events.insert(e.clone());
        }
    }

    /// D-ANNOTATION-NEEDED at each handler in `handled` (its event, and
    /// the event's name in its trigger) that binds the values of an event
    /// no `emit` names (not in `first`), whose binders nothing types
    /// (rulings ▸ Sixty-seventh round 5); its binders then read Unknown.
    pub(super) fn unnamed_handlers(
        &mut self,
        handled: &[(String, Origin)],
        first: &HashMap<String, (Rank, usize)>,
    ) {
        for (event, at) in handled {
            if first.contains_key(event) {
                continue;
            }
            let why = format!("no emit names {event}, so nothing types its values");
            let remedy = format!("emit {event} with a typed value, or delete the handler");
            let d = self
                .catalog(
                    Code::AnnotationNeeded,
                    *at,
                    &[("name", event), ("why", &why), ("example", "")],
                )
                .with_remedy(remedy);
            self.report(d);
            self.untyped_events.insert(event.clone());
        }
    }

    /// D-ANNOTATION-NEEDED at binder `b` of a handler of `event`, beyond
    /// the `count` values its earliest `emit` passes, which nothing types
    /// (04:30, Revision 119): as with a handler of an event no `emit`
    /// names, the binder then reads Unknown.
    pub(super) fn extra_binder(&mut self, event: &str, b: Ident<'a>, count: usize) {
        let d = self
            .catalog(
                Code::AnnotationNeeded,
                self.token_origin(b.span),
                &[
                    ("name", b.text),
                    ("why", &crate::events::extra_binder_why(event, count)),
                    ("example", ""),
                ],
            )
            .with_remedy(crate::events::extra_binder_remedy(event, b.text));
        self.report(d);
    }

    /// D-ANNOTATION-NEEDED at event `event`'s earliest `emit` (of `emits`,
    /// in source order), for its value at `position`, worded by `why`.
    fn untyped_payload(&mut self, event: &str, position: usize, emits: &[Emit], why: Untyped) {
        let Some(first) = emits.first() else { return };
        let count = first.values.len();
        let value = if count > 1 {
            format!("its value {}", position + 1)
        } else {
            "its value".to_owned()
        };
        let (why, remedy) = match why {
            Untyped::SelfBuilt((f, at)) => {
                let line = self.files[f as usize].span(at as usize, at as usize).line;
                // No cast helps: the relay gives a new type each time
                // around (rulings ▸ Sixty-sixth round 2).
                (
                    format!(
                        "the emit at :{line} builds {value} from its own binder, so no one type holds it"
                    ),
                    Some(format!(
                        "restructure the relay at :{line} so each emit of {event} passes one type"
                    )),
                )
            }
            Untyped::FromUnnamed(source) => (
                format!("{value} is relayed from {source}, which no emit names"),
                None,
            ),
            Untyped::Cycle => (
                format!("no emit outside a relay cycle gives {value} a type"),
                None,
            ),
        };
        // Events stay undeclared: a cast at an `emit` writes the type.
        let shown = emits
            .iter()
            .find(|m| m.values.len() == count)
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
        let mut d = self.catalog(
            Code::AnnotationNeeded,
            first.at,
            &[("name", event), ("why", &why), ("example", &example)],
        );
        if let Some(remedy) = remedy {
            d = d.with_remedy(remedy);
        }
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
                    walk(b, |s| {
                        if let StmtKind::Emit {
                            event: Some(e),
                            args,
                        } = &s.kind
                            && events.contains(e.text)
                        {
                            let values = args
                                .iter()
                                .map(|a| match super::call_args::written_value(a) {
                                    // The remedy casts the whole value
                                    // (review rv50 F8).
                                    Some(v) if loose(v) => format!("({})", self.text(v.origin)),
                                    Some(v) => self.text(v.origin).to_owned(),
                                    None => "…".to_owned(),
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

/// Whether `as T` written after `e` would bind tighter than `e`'s own
/// operator, so the remedy's cast must parenthesize it.
fn loose(e: &Expr<'_>) -> bool {
    matches!(
        e.kind,
        ExprKind::Unary(..)
            | ExprKind::Binary(..)
            | ExprKind::Coalesce(..)
            | ExprKind::Cast(..)
            | ExprKind::Is { .. }
            | ExprKind::If(..)
    )
}

/// Per event of `needy` fed only through relays from handlers of events no
/// `emit` names, with no relay cycle on the way, the first such event at
/// the chain's root (its first body's source, followed back). An event a
/// cycle reaches has none. Linear in the relays: each event resolves once,
/// when the last of its relaying events has (a topological order, so a
/// cycle's events never resolve).
fn unnamed_roots(
    needy: &HashSet<String>,
    emitted_in: &HashMap<String, Vec<Option<String>>>,
) -> HashMap<String, String> {
    let mut roots: HashMap<String, String> = HashMap::new();
    let mut waiting: HashMap<&str, usize> = HashMap::new();
    let mut relayed_into: HashMap<&str, Vec<&str>> = HashMap::new();
    let mut queue: Vec<&str> = Vec::new();
    for e in needy {
        let bs = emitted_in.get(e).map_or(&[][..], Vec::as_slice);
        let mut n = 0;
        for b in bs.iter().flatten() {
            if needy.contains(b) {
                relayed_into.entry(b.as_str()).or_default().push(e.as_str());
                n += 1;
            }
        }
        if n == 0 && !bs.is_empty() {
            queue.push(e.as_str());
        }
        waiting.insert(e.as_str(), n);
    }
    while let Some(e) = queue.pop() {
        // Every relaying event has resolved; each other body must be a
        // handler of an event no `emit` names. The first body's source
        // names the root.
        let bs = emitted_in.get(e).map_or(&[][..], Vec::as_slice);
        let source = |b: &Option<String>| match b {
            Some(b) if needy.contains(b) => roots.get(b).cloned(),
            Some(b) if !emitted_in.contains_key(b) => Some(b.clone()),
            _ => None,
        };
        let sources: Option<Vec<String>> = bs.iter().map(source).collect();
        let Some(root) = sources.and_then(|s| s.into_iter().next()) else {
            continue;
        };
        roots.insert(e.to_owned(), root);
        for d in relayed_into.get(e).into_iter().flatten() {
            if let Some(n) = waiting.get_mut(d) {
                *n -= 1;
                if *n == 0 {
                    queue.push(d);
                }
            }
        }
    }
    roots
}
