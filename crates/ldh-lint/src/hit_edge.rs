//! L-HIT-EDGE-WANTS-LEVEL (08 ▸ Lint catalog; 04 §3 ▸ Collision pairs:
//! `on hit` fires in every tick the pair overlaps): an `on hit` handler
//! that changes a field with no guard changes it once per tick of the
//! touch, not once per touch.
//!
//! Reach: each actor's `on hit` handler with no `when` guard whose body
//! holds no `kill` (of either of the pair, at any depth), at its first
//! write of one of the actor's own fields that reads that field (`hp -|=
//! 1`, `hp = hp - 1`, `pos.x += 1`): a write that does not read the field
//! (`touched = true`) leaves the same value in every tick. A write
//! through the other actor (`b.hp -= 1`) or to a `var` is not 08's row.
//! The remedy names a timer the actor already counts down outside its
//! `on hit` handlers (an unsigned field `t` written `t - n` or `t -| n`),
//! the first in source order, else `invuln`, a name for a new field.

use ldh_diag::{Code, Diagnostic};
use ldh_ir::ast::{FieldIx, HitTarget, KindId, Stmt, StmtKind, Trigger, Type};

use crate::Ctx;
use crate::owned;
use crate::units::{Owner, Unit};
use crate::walk::{self, Visit};

/// The first write that reads the field it writes, and whether a kill
/// stands anywhere in the body.
#[derive(Default)]
struct Changes<'a> {
    first: Option<(&'a Stmt, FieldIx)>,
    kills: bool,
}

impl<'a> Visit<'a> for Changes<'a> {
    fn enter(&mut self, s: &'a Stmt) {
        self.kills |= matches!(s.kind, StmtKind::Kill(_));
        if self.first.is_none()
            && let Some((f, _, value)) = owned::field_assign(s)
            && owned::reads_field(value, f)
        {
            self.first = Some((s, f));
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
        let mut c = Changes::default();
        walk::block(&u.body.block, &mut c);
        let (Some((s, f)), false) = (c.first, c.kills) else {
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
