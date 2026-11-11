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
/// and what each value has been.
#[derive(Debug, Clone)]
pub(crate) struct EmitSig {
    count: usize,
    line: u32,
    values: Vec<Slot>,
}

/// One value of an event's `emit`s. A literal constrains nothing (04 ▸
/// Events), so the value's type is the first typed one's, wherever the
/// literals fall; until one comes, the literals wait, to be held to it
/// then.
#[derive(Debug, Clone, Default)]
struct Slot {
    /// The first typed value's type and line.
    typed: Option<(Ty, u32)>,
    /// Of the literals passed before it, only those a type could refuse
    /// first, each with its line, so many `emit`s cost no more than three:
    /// the least integer, the greatest, and the first fixed-point one.
    least: Option<(i64, u32)>,
    greatest: Option<(i64, u32)>,
    fixed: Option<u32>,
}

impl Slot {
    /// Records the first `emit`'s value of type `t`, passed at `line`.
    fn pass(&mut self, t: &Ty, line: u32) {
        if literal(t) {
            self.wait(t, line);
        } else if t.is_known() {
            self.typed = Some((t.clone(), line));
        }
    }

    /// Records literal `t`, passed at `line`, before any typed value.
    fn wait(&mut self, t: &Ty, line: u32) {
        match *t {
            Ty::IntLit(v) => {
                if self.least.is_none_or(|(x, _)| v < x) {
                    self.least = Some((v, line));
                }
                if self.greatest.is_none_or(|(x, _)| v > x) {
                    self.greatest = Some((v, line));
                }
            }
            _ => {
                self.fixed.get_or_insert(line);
            }
        }
    }

    /// The literals that waited, in the order they were passed.
    fn waited(&self) -> Vec<(Ty, u32)> {
        let ints = [self.least, self.greatest].into_iter().flatten();
        let mut all: Vec<(Ty, u32)> = ints.map(|(v, line)| (Ty::IntLit(v), line)).collect();
        all.extend(self.fixed.map(|line| (Ty::FixedLit, line)));
        all.sort_by_key(|(_, line)| *line);
        all
    }
}

/// Whether `t` is a literal, which constrains nothing.
fn literal(t: &Ty) -> bool {
    matches!(t, Ty::IntLit(_) | Ty::FixedLit)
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
                .map(|v| v.typed.map_or(Ty::Unknown, |(t, _)| t));
            (event, tys.collect())
        })
        .collect()
}

/// A count of values as the message names it: `no values`, `1 value`.
fn values(n: usize) -> String {
    match n {
        0 => "no values".to_owned(),
        1 => "1 value".to_owned(),
        n => format!("{n} values"),
    }
}

/// A value's type as the message names it; an integer literal, by its
/// value, which is what a type failed to hold.
fn described(t: &Ty) -> String {
    match t {
        Ty::FixedLit => "a fixed-point literal".to_owned(),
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
        let Some(mut sig) = self.out.emits.remove(event.text) else {
            let mut values = vec![Slot::default(); tys.len()];
            for (slot, t) in values.iter_mut().zip(&tys) {
                slot.pass(t, line);
            }
            let sig = EmitSig {
                count: tys.len(),
                line,
                values,
            };
            self.out.emits.insert(event.text.to_owned(), sig);
            return;
        };
        if sig.count != tys.len() {
            let (count, first, at) = (values(tys.len()), values(sig.count), sig.line.to_string());
            self.out.emits.insert(event.text.to_owned(), sig);
            let args = [
                ("event", event.text),
                ("count", count.as_str()),
                ("line", &at),
                ("first", &first),
            ];
            self.report(Code::EmitMismatch, start, end, &args);
            return;
        }
        let disagrees = self.emit_against(event.text, &mut sig, &tys, &args, line);
        self.out.emits.insert(event.text.to_owned(), sig);
        if let Some(d) = disagrees {
            self.out.diags.push(d);
        }
    }

    /// Holds an `emit`'s values `tys`, passed at `line`, to the values the
    /// earlier `emit`s of `event` passed (`sig`), as many as these, and
    /// records them there: D-EMIT-MISMATCH at the first that disagrees, and
    /// none of the values after it recorded.
    fn emit_against(
        &self,
        event: &str,
        sig: &mut EmitSig,
        tys: &[Ty],
        args: &[Arg<'a>],
        line: u32,
    ) -> Option<Diagnostic> {
        for (i, (t, arg)) in tys.iter().zip(args).enumerate() {
            let slot = &mut sig.values[i];
            match &slot.typed {
                // A literal agrees with the type it fits; two typed values,
                // only with the same type (04 Revision 38).
                Some((want, at)) if literal(t) && !self.fits(t, want) => {
                    return Some(self.emit_mismatch(event, i, want, *at, t, arg.0));
                }
                Some((want, at)) if !literal(t) && t.is_known() && !self.same(want, t) => {
                    return Some(self.emit_mismatch(event, i, want, *at, t, arg.0));
                }
                Some(_) => {}
                None if literal(t) => slot.wait(t, line),
                None if t.is_known() => {
                    let refused = slot.waited().into_iter().find(|(l, _)| !self.fits(l, t));
                    if let Some((l, at)) = refused {
                        return Some(self.emit_mismatch(event, i, &l, at, t, arg.0));
                    }
                    slot.typed = Some((t.clone(), line));
                }
                None => {}
            }
        }
        None
    }

    /// Whether literal `lit` is a value of type `t`.
    fn fits(&self, lit: &Ty, t: &Ty) -> bool {
        match (lit, t) {
            (Ty::IntLit(v), Ty::Int(it)) => it.holds(*v),
            (Ty::FixedLit, Ty::Int(_)) => false,
            _ => self.mismatch(t, lit).is_none(),
        }
    }

    /// Whether two typed values agree: the same type, where a part the
    /// checker does not know agrees with anything. Two numeric types
    /// differ though one converts to the other.
    fn same(&self, a: &Ty, b: &Ty) -> bool {
        let numeric = |t: &Ty| matches!(t, Ty::Int(_) | Ty::Fx | Ty::Px);
        if numeric(a) && numeric(b) {
            return a == b;
        }
        self.mismatch(a, b).is_none()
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
