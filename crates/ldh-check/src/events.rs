//! Events (rulings ▸ Forty-first round 3, question 130): an event is not
//! declared. Each binder of `on Event(a, b)` takes the type of the matching
//! argument of the event's `emit`s, wherever they are, so the `emit`s are
//! read first (event_types.rs); `emit`s of one name that disagree in count
//! or type are the elaborator's D-EMIT-MISMATCH at the later one.

use std::collections::HashMap;

use ldh_diag::Code;
use ldh_syntax::ast::{Arg, Node};
use ldh_syntax::{NodeKind, Parse};

use crate::check::{Checker, Output};
use crate::symbols::Symbols;
use crate::ty::Ty;
use crate::write::fixed_num;

/// One value an `emit` passes. A literal constrains nothing (04 ▸ Events)
/// but must fit the typed values' type, so it keeps its value.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Value {
    /// A value with a type, which may be Unknown.
    Typed(Ty),
    /// An integer literal.
    Int(i64),
    /// A fixed-point literal in 256ths (write.rs `fixed_num`); None where
    /// its value is not judged.
    Fixed(Option<i64>),
}

impl Value {
    /// The value of type `t`, written `text`.
    fn of(t: Ty, text: &str) -> Value {
        match t {
            Ty::IntLit(v) => Value::Int(v),
            Ty::FixedLit => Value::Fixed(fixed_num(text)),
            t => Value::Typed(t),
        }
    }

    /// The value's type where it has a known one; a literal has none.
    pub(crate) fn typed(&self) -> Option<&Ty> {
        match self {
            Value::Typed(t) if t.is_known() => Some(t),
            _ => None,
        }
    }
}

/// One `emit` as the pass before the walk records it (event_types.rs):
/// where it stands, the event and its values.
#[derive(Debug, Clone)]
pub(crate) struct RawEmit {
    pub offset: usize,
    pub event: String,
    pub values: Vec<Value>,
}

/// The walk's empty output, holding each event's binder types. Built here,
/// out of line, rather than in `check`: the temporaries of a struct update
/// in `check`'s own frame sit under the whole walk, and cost
/// tests/review_probes2.rs's 256 nested calls their last few kilobytes of
/// stack in a debug build.
#[inline(never)]
pub(crate) fn output_with_event_types<'a>(
    symbols: &Symbols<'a>,
    files: &'a [Parse],
    writes: &HashMap<&'a str, Vec<bool>>,
    consts: &crate::const_values::ConstValues<'a>,
) -> Output {
    let (event_types, event_widths) =
        crate::event_types::event_types(symbols, files, writes, consts);
    Output {
        event_types,
        event_widths,
        ..Default::default()
    }
}

/// A count of values as the message names it: `no values`, `1 value`.
fn values(n: usize) -> String {
    match n {
        0 => "no values".to_owned(),
        1 => "1 value".to_owned(),
        n => format!("{n} values"),
    }
}

/// D-ANNOTATION-NEEDED's reason at a handler's binder beyond the `count`
/// values event `event`'s earliest `emit` passes; the elaborator words it
/// the same (core_lang/elab/infer_events_untyped.rs).
pub(crate) fn extra_binder_why(event: &str, count: usize) -> String {
    format!("emit {event} passes {}, so nothing types it", values(count))
}

/// D-ANNOTATION-NEEDED's remedy at binder `binder` of a handler of
/// `event`, beyond the values its `emit`s pass.
pub(crate) fn extra_binder_remedy(event: &str, binder: &str) -> String {
    format!("pass a typed value for {binder} in every emit {event}, or delete the binder")
}

impl<'a> Checker<'a, '_> {
    /// D-ANNOTATION-NEEDED at the event's name of the handler whose trigger
    /// is `words` (`on E(a, …)`) when no `emit` names E, so nothing types
    /// its binders (rulings ▸ Sixty-seventh round 5); in the walk only, not
    /// the pass before it, which has not met every `emit` yet.
    pub(crate) fn unnamed_event(&mut self, words: &[ldh_syntax::ast::Name<'a>]) {
        let Some(event) = words.get(1) else { return };
        if words.len() <= 2
            || self.out.raw_emits.is_some()
            || self.out.event_types.contains_key(event.text)
        {
            return;
        }
        let why = format!("no emit names {}, so nothing types its values", event.text);
        let d = self
            .diagnostic(
                Code::AnnotationNeeded,
                event.token.start,
                event.token.end(),
                &[("name", event.text), ("why", &why), ("example", "")],
            )
            .with_remedy(format!(
                "emit {} with a typed value, or delete the handler",
                event.text
            ));
        self.out.diags.push(d);
    }

    /// D-ANNOTATION-NEEDED at each binder of the handler whose trigger is
    /// `words` (`on E(a, …)`) beyond the values E's earliest `emit` passes,
    /// which nothing types (04:30, Revision 119); in the walk only. A
    /// binder only an `emit` refused for its count passes is that
    /// refusal's.
    pub(crate) fn extra_binders(&mut self, words: &[ldh_syntax::ast::Name<'a>]) {
        let Some(event) = words.get(1) else { return };
        if self.out.raw_emits.is_some() {
            return;
        }
        let Some(count) = self.out.event_types.get(event.text).map(Vec::len) else {
            return;
        };
        let widest = self.out.event_widths.get(event.text).copied().unwrap_or(0);
        for b in words.iter().skip(2 + count.max(widest)) {
            let d = self
                .diagnostic(
                    Code::AnnotationNeeded,
                    b.token.start,
                    b.token.end(),
                    &[
                        ("name", b.text),
                        ("why", &extra_binder_why(event.text, count)),
                        ("example", ""),
                    ],
                )
                .with_remedy(extra_binder_remedy(event.text, b.text));
            self.out.diags.push(d);
        }
    }

    /// The type of binder `index` of `on event(…)`.
    pub(crate) fn event_binder_type(&self, event: &str, index: usize) -> Ty {
        self.out
            .event_types
            .get(event)
            .and_then(|tys| tys.get(index))
            .cloned()
            .unwrap_or(Ty::Unknown)
    }

    /// One value an `emit` passes. An array literal, which the checker
    /// types only against an expected array, is typed by its elements here,
    /// as the elaborator types it with none expected (elab/constructs.rs ▸
    /// untyped_list): its typed elements' one type, literals beside them
    /// taking it, so `emit B([a, a])` with a `u16` `a` gives B a `u16[2]`
    /// (review rv61 F2: B was Unknown, its handler unjudged). Literals
    /// alone, or elements of two types, stay Unknown. Out of line, off the
    /// statement walk's frame.
    #[inline(never)]
    fn emit_value(&mut self, e: ldh_syntax::ast::Expr<'a>) -> Value {
        let ty = self.expr(e);
        match self.list_by_elements(e) {
            Some(t) => Value::Typed(t),
            None => Value::of(ty, e.syntax().text()),
        }
    }

    /// `emit Event(args)`: types its values and holds them to the event's
    /// earlier `emit`s; before the walk, only records them.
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
        let vals: Vec<Value> = args
            .iter()
            .map(|a| match (a.value(), a.place()) {
                (Some(e), _) => self.emit_value(e),
                (None, Some(p)) => Value::Typed(self.place(p, false)),
                _ => Value::Typed(Ty::Unknown),
            })
            .collect();
        let start = event.token.start;
        if let Some(raw) = self.out.raw_emits.as_mut() {
            let event = event.text.to_owned();
            raw.push(RawEmit {
                offset: start,
                event,
                values: vals,
            });
            return;
        }
        // Another count or a value of another type than the event's
        // earliest `emit` in source order (04:30) passed is the elaborator's
        // D-EMIT-MISMATCH (this walk visits an owner's handlers first).
        self.pool_emitted(event.text, &args, &vals);
        self.untyped_pairs_emitted(event.text, &args);
    }
}
