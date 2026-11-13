//! Events (rulings ▸ Forty-first round 3, question 130): an event is not
//! declared. Each binder of `on Event(a, b)` takes the type of the matching
//! argument of the event's `emit`s, wherever they are, so the `emit`s are
//! read first (event_types.rs); `emit`s of one name that disagree in count
//! or type are D-EMIT-MISMATCH at the later one.

use std::collections::HashMap;

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::ast::{Arg, Node};
use ldh_syntax::{NodeKind, Parse};

use crate::check::{Checker, Output};
use crate::symbols::Symbols;
use crate::ty::Ty;
use crate::write::{fixed_num, holds_fixed, holds_int};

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

    fn literal(&self) -> bool {
        !matches!(self, Value::Typed(_))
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
/// literals fall and whatever that `emit`'s other values do; until one
/// comes, the literals wait, to be held to it then.
#[derive(Debug, Clone, Default)]
struct Slot {
    /// The first typed value's type and line.
    typed: Option<(Ty, u32)>,
    /// Of the literals passed before it, only those a type could refuse
    /// first, each with its line, so many `emit`s cost no more than five:
    /// the least integer and the greatest, the first fixed-point one (no
    /// integer type holds it), and the least fixed-point one and the
    /// greatest (an `fx` or a `px` may not).
    least: Option<(i64, u32)>,
    greatest: Option<(i64, u32)>,
    fixed: Option<u32>,
    fixed_least: Option<(i64, u32)>,
    fixed_greatest: Option<(i64, u32)>,
}

/// Keeps `(v, line)` in `slot` if it is less than what it holds (`less`),
/// or if it holds nothing.
fn keep(slot: &mut Option<(i64, u32)>, v: i64, line: u32, less: bool) {
    if slot.is_none_or(|(x, _)| if less { v < x } else { v > x }) {
        *slot = Some((v, line));
    }
}

impl Slot {
    /// Records the first `emit`'s value `v`, passed at `line`.
    fn pass(&mut self, v: &Value, line: u32) {
        if v.literal() {
            self.wait(v, line);
        } else if let Some(t) = v.typed() {
            self.typed = Some((t.clone(), line));
        }
    }

    /// Records literal `v`, passed at `line`, before any typed value.
    fn wait(&mut self, v: &Value, line: u32) {
        match *v {
            Value::Int(n) => {
                keep(&mut self.least, n, line, true);
                keep(&mut self.greatest, n, line, false);
            }
            Value::Fixed(n) => {
                self.fixed.get_or_insert(line);
                if let Some(n) = n {
                    keep(&mut self.fixed_least, n, line, true);
                    keep(&mut self.fixed_greatest, n, line, false);
                }
            }
            Value::Typed(_) => {}
        }
    }

    /// The literals that waited, in the order they were passed.
    fn waited(&self) -> Vec<(Value, u32)> {
        let ints = [self.least, self.greatest].into_iter().flatten();
        let mut all: Vec<(Value, u32)> = ints.map(|(v, line)| (Value::Int(v), line)).collect();
        all.extend(self.fixed.map(|line| (Value::Fixed(None), line)));
        let fixed = [self.fixed_least, self.fixed_greatest]
            .into_iter()
            .flatten();
        all.extend(fixed.map(|(v, line)| (Value::Fixed(Some(v)), line)));
        all.sort_by_key(|(_, line)| *line);
        all
    }
}

/// Why an `emit` disagrees with the earlier `emit`s of its event.
pub(crate) enum Refusal {
    /// It passes `count` values where the first passed `first`, at `line`.
    Count {
        count: usize,
        first: usize,
        line: u32,
    },
    /// Its value `i` (from 0) is `got`, where the emit at `at` passed `want`.
    Value {
        i: usize,
        want: Value,
        at: u32,
        got: Value,
    },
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

/// A value as the message names it: a type, or an integer literal by its
/// value, which is what a type failed to hold.
fn described(v: &Value) -> String {
    match v {
        Value::Typed(t) => t.to_string(),
        Value::Int(n) => n.to_string(),
        Value::Fixed(_) => "a fixed-point literal".to_owned(),
    }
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
        let (start, end) = (event.token.start, event.token.end());
        if let Some(raw) = self.out.raw_emits.as_mut() {
            let event = event.text.to_owned();
            raw.push(RawEmit {
                offset: start,
                event,
                values: vals,
            });
            return;
        }
        self.pool_emitted(event.text, &args, &vals);
        self.untyped_pairs_emitted(event.text, &args);
        let line = self.parse.span(start, end).line;
        let mut sig = self.out.emits.remove(event.text);
        let refusal = self.admit(&mut sig, &vals, line);
        if let Some(sig) = sig {
            self.out.emits.insert(event.text.to_owned(), sig);
        }
        match refusal {
            Some(Refusal::Count { count, first, line }) => {
                let (count, first, at) = (values(count), values(first), line.to_string());
                let args = [
                    ("event", event.text),
                    ("count", count.as_str()),
                    ("line", &at),
                    ("first", &first),
                ];
                self.report(Code::EmitMismatch, start, end, &args);
            }
            Some(Refusal::Value { i, want, at, got }) => {
                let d = self.emit_mismatch(event.text, i, &want, at, &got, args[i].0);
                crate::shadow::judge_site(&mut self.out.diags, d);
            }
            None => {}
        }
    }

    /// Holds an `emit`'s values `vals`, passed at `line`, to what the
    /// earlier `emit`s of its event passed (`sig`, None before the first)
    /// and records them there: the refusal at the first value that
    /// disagrees. Each value is recorded on its own, whatever the others
    /// do, so a value the earlier `emit`s left untyped takes this one's
    /// type though another value is refused (review rv17 F2); an `emit` of
    /// another count records nothing. This is the rule event_types.rs types
    /// the binders by, so a binder's type is what D-EMIT-MISMATCH names.
    fn admit(&self, sig: &mut Option<EmitSig>, vals: &[Value], line: u32) -> Option<Refusal> {
        let Some(sig) = sig else {
            let mut slots = vec![Slot::default(); vals.len()];
            for (slot, v) in slots.iter_mut().zip(vals) {
                slot.pass(v, line);
            }
            *sig = Some(EmitSig {
                count: vals.len(),
                line,
                values: slots,
            });
            return None;
        };
        if sig.count != vals.len() {
            return Some(Refusal::Count {
                count: vals.len(),
                first: sig.count,
                line: sig.line,
            });
        }
        let mut first = None;
        for (i, v) in vals.iter().enumerate() {
            let slot = &mut sig.values[i];
            let refused = |want: Value, at: u32, got: Value| Refusal::Value { i, want, at, got };
            let refusal = match (&slot.typed, v.typed()) {
                // A literal agrees with the type it fits; two typed values,
                // only with the same type (04 Revision 38).
                (Some((want, at)), _) if v.literal() && !self.fits(v, want) => {
                    Some(refused(Value::Typed(want.clone()), *at, v.clone()))
                }
                (Some((want, at)), Some(t)) if !self.same(want, t) => {
                    Some(refused(Value::Typed(want.clone()), *at, v.clone()))
                }
                (Some(_), _) => None,
                (None, _) if v.literal() => {
                    slot.wait(v, line);
                    None
                }
                // The first typed value types the position though a
                // literal before it does not fit, which is refused here,
                // at the later `emit`.
                (None, Some(t)) => {
                    let mut waited = slot.waited().into_iter();
                    let bad = waited.find(|(l, _)| !self.fits(l, t));
                    slot.typed = Some((t.clone(), line));
                    bad.map(|(l, at)| refused(l, at, v.clone()))
                }
                (None, None) => None,
            };
            first = first.or(refusal);
        }
        first
    }

    /// Whether literal `lit` is a value of type `t`: within a number
    /// type's range as a write to it is held (write.rs), or, for any other
    /// type, a value it takes.
    fn fits(&self, lit: &Value, t: &Ty) -> bool {
        match (lit, t) {
            (Value::Int(v), t) => {
                holds_int(t, *v).unwrap_or_else(|| self.mismatch(t, &Ty::IntLit(*v)).is_none())
            }
            (Value::Fixed(_), Ty::Int(_)) => false,
            (Value::Fixed(n), Ty::Fx | Ty::Px) => n.and_then(|n| holds_fixed(t, n)).unwrap_or(true),
            (Value::Fixed(_), t) => self.mismatch(t, &Ty::FixedLit).is_none(),
            (Value::Typed(_), _) => true,
        }
    }

    /// Whether two typed values agree: the same type, where a part the
    /// checker does not know agrees with anything. Two numeric types
    /// differ though one converts to the other, as do arrays, rings and
    /// optionals of them (review rv17 F7), compared element by element
    /// before the rest of the type is.
    fn same(&self, a: &Ty, b: &Ty) -> bool {
        let numeric = |t: &Ty| matches!(t, Ty::Int(_) | Ty::Fx | Ty::Px);
        if numeric(a) && numeric(b) {
            return a == b;
        }
        let elements = match (a, b) {
            (Ty::Array(x, _), Ty::Array(y, _))
            | (Ty::Ring(x, _), Ty::Ring(y, _))
            | (Ty::Optional(x), Ty::Optional(y)) => self.same(x, y),
            _ => true,
        };
        elements && self.mismatch(a, b).is_none()
    }

    /// D-EMIT-MISMATCH's second wording, at value `i` (from 0) of an
    /// `emit`, `got` where the emit at line `at` passed `want`.
    fn emit_mismatch(
        &self,
        event: &str,
        i: usize,
        want: &Value,
        at: u32,
        got: &Value,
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
