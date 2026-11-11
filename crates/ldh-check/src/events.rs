//! Events (rulings ▸ Forty-first round 3, question 130): an event is not
//! declared. Each binder of `on Event(a, b)` takes the type of the matching
//! argument of the event's `emit`s, wherever they are, so the `emit`s are
//! read first ([`event_types`]); `emit`s of one name that disagree in count
//! or type are D-EMIT-MISMATCH at the later one.

use std::collections::HashMap;

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::ast::{Arg, Node};
use ldh_syntax::{NodeKind, Parse};

use crate::check::{Checker, Output};
use crate::symbols::Symbols;
use crate::ty::Ty;

/// What the `emit`s of one event passed so far: the first's count and line,
/// and for each value the first known type and the line that passed it.
#[derive(Debug, Clone)]
pub(crate) struct EmitSig {
    count: usize,
    line: u32,
    values: Vec<Option<(Ty, u32)>>,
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
) -> Output {
    Output {
        event_types: event_types(symbols, files, writes),
        ..Default::default()
    }
}

/// Each event's binder types, from every `emit` of the program: an item
/// with an `emit` is typed once beforehand into a scratch output, its
/// diagnostics dropped, so a handler checked before its event's `emit` is
/// typed all the same.
fn event_types<'a>(
    symbols: &Symbols<'a>,
    files: &'a [Parse],
    writes: &HashMap<&'a str, Vec<bool>>,
) -> HashMap<String, Vec<Ty>> {
    let mut scratch = Output::default();
    for (i, parse) in files.iter().enumerate() {
        let mut checker = Checker::new(symbols, parse, i, &mut scratch, writes);
        for item in parse.file().items() {
            let emits = item
                .syntax()
                .descendants()
                .iter()
                .any(|n| n.kind == NodeKind::EmitStmt);
            if emits {
                checker.item(&item);
            }
        }
    }
    scratch
        .emits
        .into_iter()
        .map(|(event, sig)| {
            let tys = sig
                .values
                .into_iter()
                .map(|v| v.map_or(Ty::Unknown, |(t, _)| binder_type(t)));
            (event, tys.collect())
        })
        .collect()
}

/// The type a binder takes from an `emit`'s value: an untyped literal says
/// nothing of the event's type, as it says nothing of an untyped `let`'s.
fn binder_type(t: Ty) -> Ty {
    match t {
        Ty::IntLit(_) | Ty::FixedLit => Ty::Unknown,
        t => t,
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

/// A value's type as the message names it.
fn described(t: &Ty) -> String {
    match t {
        Ty::IntLit(_) => "an integer".to_owned(),
        t => t.to_string(),
    }
}

impl<'a> Checker<'a, '_> {
    /// The type of binder `index` of `on event(…)`.
    pub(crate) fn event_binder_type(&self, event: &str, index: usize) -> Ty {
        self.out
            .event_types
            .get(event)
            .and_then(|tys| tys.get(index))
            .cloned()
            .unwrap_or(Ty::Unknown)
    }

    /// `emit Event(args)`: types its values and holds them to the event's
    /// earlier `emit`s.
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
        let tys: Vec<Ty> = args
            .iter()
            .map(|a| match (a.value(), a.place()) {
                (Some(e), _) => self.expr(e),
                (None, Some(p)) => self.place(p, false),
                _ => Ty::Unknown,
            })
            .collect();
        let (start, end) = (event.token.start, event.token.end());
        let line = self.parse.span(start, end).line;
        let Some(mut sig) = self.out.emits.get(event.text).cloned() else {
            let values = tys.iter().map(|t| t.is_known().then(|| (t.clone(), line)));
            let sig = EmitSig {
                count: tys.len(),
                line,
                values: values.collect(),
            };
            self.out.emits.insert(event.text.to_owned(), sig);
            return;
        };
        if sig.count != tys.len() {
            let (count, first, at) = (values(tys.len()), values(sig.count), sig.line.to_string());
            let args = [
                ("event", event.text),
                ("count", count.as_str()),
                ("line", &at),
                ("first", &first),
            ];
            self.report(Code::EmitMismatch, start, end, &args);
            return;
        }
        for (i, (t, arg)) in tys.iter().zip(&args).enumerate() {
            match &sig.values[i] {
                Some((want, at)) if t.is_known() && self.mismatch(want, t).is_some() => {
                    let d = self.emit_mismatch(event.text, i, want, *at, t, arg.0);
                    self.out.diags.push(d);
                    return;
                }
                None if t.is_known() => sig.values[i] = Some((t.clone(), line)),
                _ => {}
            }
        }
        self.out.emits.insert(event.text.to_owned(), sig);
    }

    /// D-EMIT-MISMATCH's second wording, at value `i` (from 0) of an
    /// `emit`, of type `got` where the emit at line `at` passed `want`.
    fn emit_mismatch(
        &self,
        event: &str,
        i: usize,
        want: &Ty,
        at: u32,
        got: &Ty,
        value: Node<'a>,
    ) -> Diagnostic {
        let (start, end) = value.range();
        let (n, at, got, want) = (
            (i + 1).to_string(),
            at.to_string(),
            described(got),
            described(want),
        );
        let args = [
            ("event", event),
            ("got", got.as_str()),
            ("n", &n),
            ("line", &at),
            ("want", &want),
        ];
        let d =
            Diagnostic::from_catalog_also(Code::EmitMismatch, self.parse.span(start, end), &args)
                .expect("08's second template, filled with its holes");
        if self.label.is_empty() {
            d
        } else {
            d.with_item(self.label.clone())
        }
    }
}
