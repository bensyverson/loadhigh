//! Events (rulings ▸ Eighty-first round 1 and 4; 04 ▸ Events): an event's
//! payload is declared by a top-level `event` item, written like a `fn`
//! signature, and never inferred from its `emit`s. Each `emit` is checked
//! against the declaration as a call is: its count here (D-EMIT-MISMATCH),
//! each value where its declared type is expected (emit_values.rs). A
//! handler's binders take the declared types, and one binding more values
//! than declared is D-ARG-COUNT at the first extra binder (handlers.rs).
//! An `emit` passing values, or a handler binding them, of an event no item
//! declares is D-UNKNOWN-NAME at the event's name, the declaration its
//! remedy. A payload-free event may stay undeclared.

use std::collections::HashMap;

use ldh_diag::{Code, Diagnostic};
use ldh_ir::ast::{Origin, Type};
use ldh_syntax::NodeKind;
use ldh_syntax::ast::{ItemKind, Node};

use super::super::stmt::ItemBody;
use super::super::tree::Ident;
use super::{Elab, Reported};

/// A declared event.
pub(crate) struct Declared {
    /// Each value's type, in order; None where its written type failed,
    /// which its declaration reports, so the value is poison.
    pub payload: Vec<Option<Type>>,
    /// The `event` item.
    pub origin: Origin,
}

/// A count of values as the messages name it: `no values`, `1 value`.
fn values(n: usize) -> String {
    match n {
        0 => "no values".to_owned(),
        1 => "1 value".to_owned(),
        n => format!("{n} values"),
    }
}

impl<'a> Elab<'a, '_> {
    /// Gathers the declared events into [`Elab::events`] and numbers every
    /// event, declared or named by an `emit` or a handler, in name order.
    pub(super) fn number_events(&mut self) {
        let Some(core) = self.core else { return };
        let mut named: Vec<String> = Vec::new();
        for item in core.files.iter().flatten() {
            let (ItemKind::Event, ItemBody::Event { .. }, Some(n)) =
                (item.kind, &item.body, item.name)
            else {
                continue;
            };
            // A second declaration of the name is D-MEMBER-TWICE (today's
            // checker's); the first is meant.
            if self.events.contains_key(n.text) {
                continue;
            }
            let payload = self
                .decls
                .syms
                .events
                .get(n.text)
                .map(|p| p.iter().map(|f| self.decls.ty(&f.ty)).collect())
                .unwrap_or_default();
            let origin = item.origin;
            self.events
                .insert(n.text.to_owned(), Declared { payload, origin });
            named.push(n.text.to_owned());
        }
        for parse in self.files {
            let root = Node::new(parse.root(), parse.source());
            for d in parse.root().descendants() {
                if d.kind == NodeKind::EmitStmt
                    && let Some(e) = Node::new(d, root.source).words().nth(1)
                {
                    named.push(e.text.to_owned());
                }
            }
        }
        named.extend(super::program_decls::handler_events(core));
        named.sort();
        named.dedup();
        self.event_ids = named
            .into_iter()
            .enumerate()
            .map(|(i, n)| (n, i as u32))
            .collect();
    }

    /// Where event `event`'s declaration stands, as a message read at
    /// `from` names it: `:3` in its file, `b.ldh:3` in another.
    pub(super) fn declared_at(&self, event: &str, from: Origin) -> String {
        let Some(d) = self.events.get(event) else {
            return String::new();
        };
        let at = self.span(d.origin.file.0, d.origin.span);
        if d.origin.file == from.file {
            format!(":{}", at.line)
        } else {
            format!("{}:{}", at.file, at.line)
        }
    }

    /// D-EMIT-MISMATCH at `emit event(…)`, passing `count` values, where
    /// the declaration declares another count; None where they agree or
    /// the event is not declared.
    pub(super) fn emit_count(
        &mut self,
        at: Origin,
        event: Ident<'_>,
        count: usize,
    ) -> Option<Reported> {
        let declared = self.events.get(event.text)?.payload.len();
        if declared == count {
            return None;
        }
        let where_ = Origin {
            span: event.span,
            ..at
        };
        let decl = self.declared_at(event.text, at);
        let params = self.event_params(event.text);
        let shown = params.as_deref().unwrap_or("");
        let d = self.catalog(
            Code::EmitMismatch,
            where_,
            &[
                ("event", event.text),
                ("count", &values(count)),
                ("first", &values(declared)),
                ("at", &decl),
                ("params", shown),
            ],
        );
        let d = Self::emit_remedy(d, event.text, params.as_deref());
        Some(self.report(d))
    }

    /// Event `event`'s values as its declaration writes them, `n: u8, at:
    /// v2`, if one declares it: D-EMIT-MISMATCH's remedy shows them
    /// (diagnostics audit ▸ Part 1).
    pub(super) fn event_params(&self, event: &str) -> Option<String> {
        let fields = self.decls.syms.events.get(event)?;
        let params: Vec<String> = fields
            .iter()
            .map(|f| format!("{}: {}", f.name, f.ty))
            .collect();
        Some(params.join(", "))
    }

    /// D-EMIT-MISMATCH `d` for `event`, its remedy without the
    /// declaration where none is found to show.
    pub(super) fn emit_remedy(d: Diagnostic, event: &str, params: Option<&str>) -> Diagnostic {
        match params {
            Some(_) => d,
            None => d.with_remedy(format!("pass what event {event} declares, in its order")),
        }
    }

    /// D-UNKNOWN-NAME at `event`, an `emit` passing values or a handler
    /// binding them, of an event no item declares; the remedy declares it,
    /// and the nearest declared event is named.
    pub(super) fn undeclared_event(&mut self, event: Ident<'_>, at: Origin) -> Reported {
        let where_ = Origin {
            span: event.span,
            ..at
        };
        // A name the program declares as something else is no unknown
        // name, and declaring the event under it would be D-MEMBER-TWICE
        // (review rv80 F3): say what it is.
        if let Some(what) = self.declared_as(event.text) {
            let o = self.span(where_.file.0, where_.span);
            let d = Diagnostic::new(
                Code::UnknownName,
                o,
                format!("{} is {what}, not an event", event.text),
            )
            .with_remedy(
                "name an event, or declare one at the top level under a name of its own: event NAME(…)",
            );
            self.report_moved(vec![d]);
            return Reported::issued();
        }
        let declared = self.events.keys().map(String::as_str);
        let near = crate::nearest::closest(event.text, declared).join(", ");
        let d = if near.is_empty() {
            self.catalog_also(Code::UnknownName, where_, &[("name", event.text)])
        } else {
            self.catalog(
                Code::UnknownName,
                where_,
                &[("name", event.text), ("nearest", &near)],
            )
        };
        let d = d.with_remedy(format!(
            "declare it at the top level with a type per value: event {}(…)",
            event.text
        ));
        self.report_moved(vec![d]);
        Reported::issued()
    }

    /// What top-level name `name` declares, as a message names it (`the
    /// var w`, `a std module`), where the program declares it as no event.
    fn declared_as(&self, name: &str) -> Option<String> {
        let def = self.decls.syms.def(name)?;
        if def == crate::symbols::Def::Event {
            return None;
        }
        let word = self.files.iter().find_map(|p| {
            p.file()
                .items()
                .find(|i| i.name().is_some_and(|n| n.text == name))
                .and_then(|i| i.item_words().first().map(|w| w.text.to_owned()))
        });
        Some(match (word, def) {
            (Some(w), _) => format!("the {w} {name}"),
            (None, crate::symbols::Def::Module) => "a std module".to_owned(),
            (None, _) => "a declared name".to_owned(),
        })
    }

    /// D-ARG-COUNT at binder `b`, the first a handler of `event` binds past
    /// the `declared` values its declaration declares, `bound` in all.
    pub(super) fn extra_binder(
        &mut self,
        (event, b): (&str, Ident<'_>),
        (bound, declared): (usize, usize),
        at: Origin,
    ) -> Reported {
        let decl = self.declared_at(event, at);
        let message = format!(
            "on {event} binds {}; event {event} declares {} at {decl}",
            values(bound),
            values(declared)
        );
        let o = self.token_origin(b.span);
        let d = Diagnostic::new(Code::ArgCount, self.span(o.file.0, o.span), message)
            .with_remedy(format!("bind at most the values event {event} declares"));
        self.report_moved(vec![d]);
        Reported::issued()
    }

    /// Declared event `event`'s payload, its id and its declared types.
    pub(super) fn event_payload(&self, event: &str) -> Option<&[Option<Type>]> {
        self.events.get(event).map(|d| d.payload.as_slice())
    }
}

/// The program's events by name for the skeleton: each declared one's
/// payload and origin; an undeclared one carries no values.
pub(super) fn event_list<'e>(
    events: &'e HashMap<String, Declared>,
    ids: &HashMap<String, u32>,
) -> Vec<(String, Option<&'e Declared>)> {
    let mut names: Vec<(&String, &u32)> = ids.iter().collect();
    names.sort_by_key(|(_, i)| **i);
    names
        .into_iter()
        .map(|(n, _)| (n.clone(), events.get(n)))
        .collect()
}
