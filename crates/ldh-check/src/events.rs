//! Events in the walk (rulings ▸ Eighty-first round 1 and 4): an event's
//! payload is declared by a top-level `event` item, so a handler's binders
//! take the declared types. Every refusal of an `emit` or a handler
//! against the declaration, or of one that names no declaration, is the
//! elaborator's (core_lang/elab/events.rs); the walk only types what the
//! `emit` passes and checks the declaration's written types.

use ldh_syntax::NodeKind;
use ldh_syntax::ast::{Arg, Item, Node};

use crate::arg_binding::param_for;
use crate::check::Checker;
use crate::ty::Ty;

/// D-POOL-TYPE-PLACE's place word for a value of an event's payload,
/// named `{value} of event {event}` (`value p of event Hit`).
pub(crate) const EVENT_VALUE_PLACE: &str = "value";

impl<'a> Checker<'a, '_> {
    /// The type of binder `index` of `on event(…)`: the declared type of
    /// that value; Unknown for an undeclared event or a binder past the
    /// payload, which the elaborator refuses.
    pub(crate) fn event_binder_type(&self, event: &str, index: usize) -> Ty {
        self.syms
            .events
            .get(event)
            .and_then(|p| p.get(index))
            .map_or(Ty::Unknown, |f| f.ty.clone())
    }

    /// `emit Event(args)`: types each value where its declared type is
    /// expected, as a call's argument (`emit Turned(.left)`); the elaborator
    /// checks them against the declaration. Out of line, off the statement
    /// walk's frame.
    #[inline(never)]
    pub(crate) fn emit(&mut self, n: Node<'a>) {
        let Some(event) = n.words().nth(1) else {
            self.descend(n);
            return;
        };
        let args: Vec<Arg<'a>> = n
            .child(NodeKind::Args)
            .into_iter()
            .flat_map(|a| a.children().filter_map(Arg::cast))
            .collect();
        for (i, a) in args.iter().enumerate() {
            match (a.value(), a.place()) {
                (Some(e), _) => {
                    // A label binds the value it names, as at a call.
                    let at = match self.syms.events.get(event.text) {
                        Some(params) => param_for(params, &args, i).map(|(p, _)| p),
                        None => Some(i),
                    };
                    let want = at.map_or(Ty::Unknown, |p| self.event_binder_type(event.text, p));
                    self.expr_expecting(e, &want);
                }
                (None, Some(p)) => {
                    self.place(p, false);
                }
                _ => {}
            }
        }
    }

    /// `event E(name: type, …)`: each written type resolved (D-UNKNOWN-NAME
    /// for a name it does not declare) and refused where it holds a pool,
    /// which a handler's binder would keep (D-POOL-TYPE-PLACE).
    pub(crate) fn event_payload(&mut self, item: &Item<'a>, event: &str) {
        for p in item.event_payload() {
            let (Some(n), Some(t)) = (p.name(), p.ty()) else {
                continue;
            };
            self.resolve_type(t);
            let name = format!("{} of event {event}", n.text);
            let at = (n.token.start, n.token.end());
            self.pool_written(EVENT_VALUE_PLACE, &name, at, t);
        }
    }
}
