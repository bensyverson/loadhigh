//! L-HIT-EDGE-WANTS-LEVEL (08 ▸ Lint catalog; 04 §3 ▸ Collision pairs:
//! `on hit` fires in every tick the pair overlaps): an `on hit` handler
//! that changes a field with no guard changes it once per tick of the
//! touch, not once per touch.
//!
//! Reach: each actor's `on hit` handler with no `when` guard whose body
//! holds no `kill` (of either of the pair, at any depth) and no wait (a
//! handler that waits ignores the hits of its wait, 04 §2), at its first
//! write of one of the actor's own fields that reads that field (`hp -|=
//! 1`, `hp = hp - 1`): a write that does not read the field (`touched =
//! true`) leaves the same value in every tick, one under an `if` or
//! `guard` whose test reads a field the body writes is guarded (`if
//! invuln == 0 { hp -|= 1; invuln = 60 }`, the remedy written in the
//! body), and one that moves the actor's own `pos` ends the touch (04 §3).
//! A write through the other actor (`b.hp -= 1`) or to a `var` is not
//! 08's row.
//! The remedy names a timer the actor already counts down outside its
//! `on hit` handlers (an unsigned field `t` written `t - n` or `t -| n`),
//! the first in source order, else `invuln`, a name for a new field.

use ldh_diag::{Code, Diagnostic};
use ldh_ir::ast::{
    Block, Clause, FieldIx, HitTarget, KindId, Place, Stmt, StmtKind, Trigger, Type,
};

use crate::Ctx;
use crate::owned;
use crate::units::{Owner, Unit};
use crate::walk::{self, Visit};

/// What a body writes, and whether a kill stands in it.
#[derive(Default)]
struct Facts {
    written: Vec<FieldIx>,
    kills: bool,
}

impl<'a> Visit<'a> for Facts {
    fn enter(&mut self, s: &'a Stmt) {
        self.kills |= matches!(s.kind, StmtKind::Kill(_));
    }

    fn write(&mut self, p: &'a Place) {
        self.written.extend(owned::written_field(p));
    }
}

/// The first write that reads the field it writes and that no test of a
/// field the body writes guards: `if invuln == 0 { hp -|= 1; invuln = 60
/// }` is the remedy written in the body. A write moving the actor's own
/// `pos` ends the touch (04 §3), so it is not a repeated change.
struct Changes<'a, 'c> {
    cx: &'c Ctx<'a>,
    owner: Owner,
    written: &'c [FieldIx],
    /// The fields read by the tests above the statement.
    tests: Vec<FieldIx>,
    first: Option<(&'a Stmt, FieldIx)>,
}

impl<'a> Changes<'a, '_> {
    fn block(&mut self, b: &'a Block) {
        let mark = self.tests.len();
        for s in b {
            self.stmt(s);
        }
        self.tests.truncate(mark);
    }

    fn stmt(&mut self, s: &'a Stmt) {
        if self.first.is_none()
            && let Some((f, _, value)) = owned::field_assign(s)
            && owned::reads_field(value, f)
            && !self.tests.iter().any(|t| self.written.contains(t))
            && owned::field(self.cx, self.owner, f).is_some_and(|d| d.name != "pos")
        {
            self.first = Some((s, f));
        }
        let reads: Vec<FieldIx> = match &s.kind {
            StmtKind::If { clauses, .. } | StmtKind::Guard { clauses, .. } => clauses
                .iter()
                .flat_map(|c| {
                    let (Clause::Test(e) | Clause::Let { value: e, .. }) = c;
                    owned::fields_read(e)
                })
                .collect(),
            StmtKind::While { cond, .. } => owned::fields_read(cond),
            StmtKind::Match { scrutinee, arms } => std::iter::once(scrutinee)
                .chain(arms.iter().filter_map(|a| a.guard.as_ref()))
                .flat_map(owned::fields_read)
                .collect(),
            _ => Vec::new(),
        };
        let mark = self.tests.len();
        self.tests.extend(reads.iter().copied());
        for b in walk::sub_blocks(s) {
            self.block(b);
        }
        self.tests.truncate(mark);
        // A guard's test holds for the rest of its block.
        if matches!(s.kind, StmtKind::Guard { .. }) {
            self.tests.extend(reads);
        }
    }
}

/// The unsigned fields counted down, each with where.
struct Timers<'a> {
    found: Vec<(&'a Stmt, FieldIx)>,
}

impl<'a> Visit<'a> for Timers<'a> {
    fn enter(&mut self, s: &'a Stmt) {
        if let Some((f, place, value)) = owned::field_assign(s)
            && place.segs.is_empty()
            && matches!(&place.ty, Type::Scalar(sc) if sc.integer() && !sc.signed())
            && owned::counts_down(value, f)
        {
            self.found.push((s, f));
        }
    }
}

fn is_hit(u: &Unit<'_>) -> bool {
    u.handler
        .is_some_and(|h| matches!(h.trigger, Trigger::Hit { .. }))
}

pub(crate) fn check(cx: &Ctx<'_>) -> Vec<Diagnostic> {
    let units = walk::units(cx);
    // Each kind's timers, from its bodies other than its `on hit` handlers.
    let mut timers: Vec<Vec<(&Stmt, FieldIx)>> = vec![Vec::new(); cx.typed.kinds.len()];
    for u in &units {
        if let Owner::Kind(k) = u.owner
            && !is_hit(u)
        {
            let mut t = Timers { found: Vec::new() };
            walk::unit(u, &mut t);
            timers[k.0 as usize].extend(t.found);
        }
    }
    for t in &mut timers {
        t.sort_by_key(|(s, _)| s.origin.span.start);
    }
    let mut out = Vec::new();
    for u in &units {
        let (Owner::Kind(k), Some(h)) = (u.owner, u.handler) else {
            continue;
        };
        let Trigger::Hit { target, .. } = h.trigger else {
            continue;
        };
        if h.when.is_some() {
            continue;
        }
        // A handler that waits ignores the hits of its wait (04 §2), so
        // one touch does not change a field in each of its ticks.
        if owned::first_wait(&u.body.block).is_some() {
            continue;
        }
        let mut facts = Facts::default();
        walk::block(&u.body.block, &mut facts);
        if facts.kills {
            continue;
        }
        let mut c = Changes {
            cx,
            owner: u.owner,
            written: &facts.written,
            tests: Vec::new(),
            first: None,
        };
        c.block(&u.body.block);
        let Some((s, f)) = c.first else {
            continue;
        };
        if !cx.own(s.origin) {
            continue;
        }
        let Some(field) = owned::field(cx, u.owner, f) else {
            continue;
        };
        let timer = timers[k.0 as usize]
            .iter()
            .find(|(_, t)| *t != f)
            .and_then(|(_, t)| owned::field(cx, u.owner, *t))
            .map_or("invuln", |d| d.name.as_str());
        out.push(
            cx.diag(
                Code::HitEdgeWantsLevel,
                s.origin,
                &[
                    ("kind", target_name(cx, target)),
                    ("field", &field.name),
                    ("timer", timer),
                ],
            )
            .with_item(u.label.clone()),
        );
    }
    out
}

fn target_name<'a>(cx: &Ctx<'a>, target: HitTarget) -> &'a str {
    match target {
        HitTarget::Kind(KindId(k)) => &cx.typed.kinds[k as usize].name,
        HitTarget::Protocol(p) => &cx.typed.protocols[p.0 as usize].name,
    }
}
