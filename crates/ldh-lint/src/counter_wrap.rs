//! L-COUNTER-WRAP (08 ▸ Lint catalog; Revision 89): `hp -= 1` on an
//! unsigned field in a handler, unguarded, wraps past 0 on the ROM (and
//! stops the interpreter) when two decrements land before the code that
//! waits for 0 runs, so that code never sees 0.
//!
//! Reach: each handler of an actor or a scene, at each `f -= 1` (as
//! written) on one of the owner's own unsigned integer fields that no
//! enclosing `if`, `while` or `match` guard, earlier `guard` in an
//! enclosing block, or the handler's own trigger or `when` reads; judged
//! only where the owner tests `f == 0` (or `0 == f`): the trigger 08's
//! message names, a `when` handler's trigger first, else the first such
//! test in source order in the owner's bodies, named with its line. A
//! decrement by more than 1 is not 08's row, which names `-= 1`; a field
//! of another actor, a `var`, and a script's decrement are not judged.

use std::collections::HashMap;

use ldh_diag::{Code, Diagnostic};
use ldh_ir::ast::{BinaryOp, Block, Expr, ExprKind, FieldIx, Name, Stmt, StmtKind, Trigger, Type};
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

/// Each `f == 0` test, at the comparison.
#[derive(Default)]
struct ZeroTests<'a> {
    found: Vec<(FieldIx, &'a Expr)>,
}

impl<'a> Visit<'a> for ZeroTests<'a> {
    fn expr(&mut self, e: &'a Expr) {
        if let Some(f) = zero_test(e) {
            self.found.push((f, e));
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
                    ldh_ir::ast::Clause::Test(e) | ldh_ir::ast::Clause::Let { value: e, .. } => e,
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
        self.guarded.extend(reads);
        for b in walk::sub_blocks(s) {
            self.block(b);
        }
        self.guarded.truncate(mark);
    }
}

fn words(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub(crate) fn check(cx: &Ctx<'_>) -> Vec<Diagnostic> {
    let units = walk::units(cx);
    // Each owner's zero tests, `when` triggers first: (owner, field, trigger).
    let mut triggers: HashMap<(Owner, FieldIx), String> = HashMap::new();
    let mut others: Vec<(Owner, FieldIx, &Expr)> = Vec::new();
    for u in &units {
        if !matches!(u.owner, Owner::Kind(_) | Owner::Scene(_)) {
            continue;
        }
        if let Some(h) = u.handler
            && let Trigger::When(e) = &h.trigger
            && let Some(f) = zero_test(e)
        {
            triggers
                .entry((u.owner, f))
                .or_insert_with(|| format!("when {}", words(cx.text(e.origin))));
        }
        let mut z = ZeroTests::default();
        walk::unit(u, &mut z);
        others.extend(z.found.into_iter().map(|(f, e)| (u.owner, f, e)));
    }
    others.sort_by_key(|(_, _, e)| (e.origin.file.0, e.origin.span.start));
    for (owner, f, e) in others {
        if cx.in_program(e.origin) {
            triggers.entry((owner, f)).or_insert_with(|| {
                format!("{} at :{}", words(cx.text(e.origin)), cx.line(e.origin))
            });
        }
    }
    let trigger = |owner: Owner, f: FieldIx| triggers.get(&(owner, f)).map(String::as_str);
    let mut out = Vec::new();
    for u in &units {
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
            report(cx, u, s, f, trigger(u.owner, f), &mut out);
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
    out.push(
        cx.diag(
            Code::CounterWrap,
            s.origin,
            &[
                ("field", &field.name),
                ("handler", &handler),
                ("ty", sc.name()),
                ("trigger", trigger),
            ],
        )
        .with_item(u.label.clone()),
    );
}
