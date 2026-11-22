//! L-COUNTER-WRAP (08 ▸ Lint catalog; Revision 89): `hp -= 1` on an
//! unsigned field in a handler, unguarded, wraps past 0 on the ROM (and
//! stops the interpreter) when two decrements land before the code that
//! waits for 0 runs, so that code never sees 0.
//!
//! Reach: each handler of an actor or a scene, at each `f -= 1` (as
//! written) on one of the owner's own unsigned integer fields that no
//! enclosing `if`, `while` or `match` guard, earlier `guard` in an
//! enclosing block, an earlier `if` of the block with no else whose block
//! leaves (`if hp == 0 { return }`), or the handler's own trigger or
//! `when` reads; judged
//! only where the owner tests `f == 0` (or `0 == f`): the trigger 08's
//! message names, a `when` handler's trigger first, else the first such
//! test in source order in the owner's bodies, named with its line, leaving
//! out a test after the decrement in the same handler whose `if` block
//! kills self or leaves (a slot that kills itself enters no more handlers
//! that tick, so the count stops at 0). A
//! decrement by more than 1 is not 08's row, which names `-= 1`; a field
//! of another actor, a `var`, and a script's decrement are not judged.

use std::collections::HashMap;

use ldh_diag::{Code, Diagnostic};
use ldh_ir::ast::{
    BinaryOp, Block, Clause, Expr, ExprKind, FieldIx, Name, Stmt, StmtKind, Trigger, Type,
};
use ldh_tables::BinOp;

use crate::Ctx;
use crate::owned;
use crate::units::{Owner, Unit};
use crate::walk::{self, Visit};

/// The field `e` tests against 0 with `==`.
fn zero_test(e: &Expr) -> Option<FieldIx> {
    let ExprKind::Binary {
        op: BinaryOp::Arith(BinOp::Eq),
        lhs,
        rhs,
        ..
    } = &owned::bare(e).kind
    else {
        return None;
    };
    let (lhs, rhs) = (owned::bare(lhs), owned::bare(rhs));
    let zero = |e: &Expr| matches!(&e.kind, ExprKind::Const(v) if v.raw() == 0);
    let field = |e: &Expr| match e.kind {
        ExprKind::Name(Name::OwnerField(f)) => Some(f),
        _ => None,
    };
    if zero(rhs) {
        field(lhs)
    } else if zero(lhs) {
        field(rhs)
    } else {
        None
    }
}

/// One `f == 0` test, at the comparison.
struct Zero<'a> {
    field: FieldIx,
    expr: &'a Expr,
    /// Whether it sits in the test of an `if` whose block kills self or
    /// leaves, so the slot (or the handler) goes no further.
    ends: bool,
}

/// Each `f == 0` test.
#[derive(Default)]
struct ZeroTests<'a> {
    found: Vec<Zero<'a>>,
    /// The (file, start, end) of each test of an `if` whose block ends
    /// the handler or the slot.
    ending: Vec<(u32, u32, u32)>,
}

impl<'a> Visit<'a> for ZeroTests<'a> {
    fn enter(&mut self, s: &'a Stmt) {
        if let StmtKind::If { clauses, then, .. } = &s.kind
            && owned::leaves_or_kills(then)
        {
            for c in clauses {
                let (Clause::Test(e) | Clause::Let { value: e, .. }) = c;
                let o = e.origin;
                self.ending.push((o.file.0, o.span.start, o.span.end));
            }
        }
    }

    fn expr(&mut self, e: &'a Expr) {
        if let Some(field) = zero_test(e) {
            let o = e.origin;
            let ends = self
                .ending
                .iter()
                .any(|&(f, a, b)| f == o.file.0 && a <= o.span.start && o.span.end <= b);
            self.found.push(Zero {
                field,
                expr: e,
                ends,
            });
        }
    }
}

/// The decrements no guard reads, in source order.
struct Decrements<'a, 'c> {
    cx: &'c Ctx<'a>,
    owner: Owner,
    guarded: Vec<FieldIx>,
    found: Vec<(&'a Stmt, FieldIx)>,
}

impl<'a> Decrements<'a, '_> {
    fn block(&mut self, b: &'a Block) {
        let mark = self.guarded.len();
        for s in b {
            self.stmt(s);
        }
        self.guarded.truncate(mark);
    }

    fn stmt(&mut self, s: &'a Stmt) {
        let tests: Vec<&Expr> = match &s.kind {
            StmtKind::If { clauses, .. } | StmtKind::Guard { clauses, .. } => clauses
                .iter()
                .map(|c| match c {
                    Clause::Test(e) | Clause::Let { value: e, .. } => e,
                })
                .collect(),
            StmtKind::While { cond, .. } => vec![cond],
            StmtKind::Match { scrutinee, arms } => std::iter::once(scrutinee)
                .chain(arms.iter().filter_map(|a| a.guard.as_ref()))
                .collect(),
            _ => Vec::new(),
        };
        let reads: Vec<FieldIx> = tests.iter().flat_map(|e| owned::fields_read(e)).collect();
        if let StmtKind::Guard { otherwise, .. } = &s.kind {
            self.block(otherwise);
            // A guard's test holds for the rest of its block.
            self.guarded.extend(reads);
            return;
        }
        if let Some((f, place, _)) = owned::field_assign(s)
            && place.segs.is_empty()
            && !self.guarded.contains(&f)
            && let Some(d) = owned::field(self.cx, self.owner, f)
            && matches!(&d.ty, Type::Scalar(sc) if sc.integer() && !sc.signed())
            && words(self.cx.text(s.origin)) == format!("{} -= 1", d.name)
        {
            self.found.push((s, f));
        }
        let mark = self.guarded.len();
        self.guarded.extend(reads.iter().copied());
        for b in walk::sub_blocks(s) {
            self.block(b);
        }
        self.guarded.truncate(mark);
        // `if hp == 0 { return }` guards the rest of its block as a
        // `guard` does.
        if let StmtKind::If {
            then,
            otherwise: None,
            ..
        } = &s.kind
            && owned::leaves(then)
        {
            self.guarded.extend(reads);
        }
    }
}

fn words(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A zero test of an owner's field, and where it is.
struct Test<'a> {
    expr: &'a Expr,
    /// The unit whose body or trigger holds it.
    unit: usize,
    ends: bool,
}

/// The zero test the decrement at `s` (in unit `unit`) waits on: a `when`
/// trigger first, else the first test in source order, leaving out a test
/// after the decrement in the same handler whose block kills self or
/// leaves (a slot that kills itself enters no more handlers that tick, so
/// the count stops at 0).
fn trigger_of(
    cx: &Ctx<'_>,
    whens: &HashMap<(Owner, FieldIx), String>,
    tests: &HashMap<(Owner, FieldIx), Vec<Test<'_>>>,
    owner: Owner,
    f: FieldIx,
    unit: usize,
    s: &Stmt,
) -> Option<String> {
    if let Some(w) = whens.get(&(owner, f)) {
        return Some(w.clone());
    }
    tests
        .get(&(owner, f))?
        .iter()
        .filter(|t| cx.in_program(t.expr.origin))
        .find(|t| {
            !(t.unit == unit
                && t.ends
                && t.expr.origin.file == s.origin.file
                && t.expr.origin.span.start > s.origin.span.start)
        })
        .map(|t| {
            format!(
                "{} at :{}",
                words(cx.text(t.expr.origin)),
                cx.line(t.expr.origin)
            )
        })
}

pub(crate) fn check(cx: &Ctx<'_>) -> Vec<Diagnostic> {
    let units = walk::units(cx);
    // Each owner's `when` triggers on a zero test: (owner, field) to text.
    let mut whens: HashMap<(Owner, FieldIx), String> = HashMap::new();
    let mut tests: HashMap<(Owner, FieldIx), Vec<Test<'_>>> = HashMap::new();
    for (i, u) in units.iter().enumerate() {
        if !matches!(u.owner, Owner::Kind(_) | Owner::Scene(_)) {
            continue;
        }
        if let Some(h) = u.handler
            && let Trigger::When(e) = &h.trigger
            && let Some(f) = zero_test(e)
        {
            whens
                .entry((u.owner, f))
                .or_insert_with(|| format!("when {}", words(cx.text(e.origin))));
        }
        let mut z = ZeroTests::default();
        walk::unit(u, &mut z);
        for z in z.found {
            tests.entry((u.owner, z.field)).or_default().push(Test {
                expr: z.expr,
                unit: i,
                ends: z.ends,
            });
        }
    }
    for t in tests.values_mut() {
        t.sort_by_key(|t| (t.expr.origin.file.0, t.expr.origin.span.start));
    }
    let mut out = Vec::new();
    for (i, u) in units.iter().enumerate() {
        let Some(h) = u.handler else { continue };
        if !matches!(u.owner, Owner::Kind(_) | Owner::Scene(_)) {
            continue;
        }
        let mut guards: Vec<FieldIx> = h.when.iter().flat_map(owned::fields_read).collect();
        if let Trigger::When(e) = &h.trigger {
            guards.extend(owned::fields_read(e));
        }
        let mut d = Decrements {
            cx,
            owner: u.owner,
            guarded: guards,
            found: Vec::new(),
        };
        d.block(&u.body.block);
        for (s, f) in d.found {
            let trigger = trigger_of(cx, &whens, &tests, u.owner, f, i, s);
            report(cx, u, s, f, trigger.as_deref(), &mut out);
        }
    }
    out
}

fn report(
    cx: &Ctx<'_>,
    u: &Unit<'_>,
    s: &Stmt,
    f: FieldIx,
    trigger: Option<&str>,
    out: &mut Vec<Diagnostic>,
) {
    let (Some(trigger), Some(field)) = (trigger, owned::field(cx, u.owner, f)) else {
        return;
    };
    let Type::Scalar(sc) = &field.ty else { return };
    if !cx.own(s.origin) {
        return;
    }
    let Some(h) = u.handler else { return };
    let handler = format!("handler {}", walk::handler_name(cx, h));
    let d = cx
        .diag(
            Code::CounterWrap,
            s.origin,
            &[
                ("field", &field.name),
                ("handler", &handler),
                ("ty", sc.name()),
                ("trigger", trigger),
            ],
        )
        .with_item(u.label.clone());
    // `-|=` stops at 0, where the trigger then sees it (08 rule 5's own
    // example of a suggestion).
    let d = match cx.text(s.origin).find("-=") {
        Some(i) => {
            let at = s.origin.span.start as usize + i;
            let span = cx.parse(s.origin).span(at, at + 2);
            d.clone().with_suggestion(span, "-=", "-|=").unwrap_or(d)
        }
        None => d,
    };
    out.push(d);
}
