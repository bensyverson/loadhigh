//! L-HANDLER-WAITS (08 ▸ Lint catalog; 04 §2 ▸ Handlers can wait): while
//! a handler waits its trigger is ignored, so an `on hit` handler that
//! waits drops the hits that come meanwhile, when the hitter is used up
//! by the touch (rulings ▸ Hundred-twenty-third round 3).
//!
//! Reach: each `on hit` handler of an actor whose body holds a `wait` or
//! an `await` (a statement, or an `await` inside one) at any depth, at its
//! first wait in source order, where the touch consumes the hitter: the
//! handler kills its binder (`kill s`) at its top level before that wait,
//! or an `on hit` handler of the hitter's kind for this kind, with no
//! `when` guard, kills itself at its top level before its own first wait.
//! A hitter that survives the touch hits again when the wait ends
//! (invulnerability frames), and a press is never consumed, so neither is
//! judged. A called proc cannot wait (D-PROC-WAITS) and a task is only
//! ever awaited, so the body's own waits are all of them. `on release`,
//! `every`, `when`, `on press` and an event's handler are not 08's row; a
//! `race` or `par` waits through the waits in its branches, which the walk
//! finds.

use ldh_diag::{Code, Diagnostic};
use ldh_ir::ast::{
    Block, Expr, ExprKind, HitTarget, KillTarget, KindDecl, KindId, LocalSlot, Name, StmtKind,
    Trigger,
};

use crate::Ctx;
use crate::owned;
use crate::units::Owner;
use crate::walk;

/// Whether `b` kills (`kill s` of `binder`, or `kill` of itself when
/// `binder` is `None`) at its top level, before any statement that waits.
fn consumes(b: &Block, binder: Option<LocalSlot>) -> bool {
    for s in b {
        if owned::first_wait_in(s).is_some() {
            return false;
        }
        match (&s.kind, binder) {
            (StmtKind::Kill(KillTarget::SelfActor), None) => return true,
            (StmtKind::Kill(KillTarget::Actor(e)), Some(slot)) if names(e, slot) => return true,
            _ => {}
        }
    }
    false
}

fn names(e: &Expr, slot: LocalSlot) -> bool {
    matches!(owned::bare(e).kind, ExprKind::Name(Name::Local(l)) if l == slot)
}

/// Whether `hitter` has an `on hit` handler for `victim` that kills the
/// hitter as the touch lands.
fn hitter_kills_itself(cx: &Ctx<'_>, hitter: &KindDecl, victim: KindId) -> bool {
    let victim_decl = &cx.typed.kinds[victim.0 as usize];
    hitter.handlers.iter().any(|h| {
        let Trigger::Hit { target, .. } = h.trigger else {
            return false;
        };
        let hits_victim = match target {
            HitTarget::Kind(k) => k == victim,
            HitTarget::Protocol(p) => victim_decl.conforms.iter().any(|c| c.protocol == p),
        };
        hits_victim && h.when.is_none() && consumes(&h.body.block, None)
    })
}

/// Whether the hit handler `h` of kind `victim` leaves its hitter used up.
fn consumed(
    cx: &Ctx<'_>,
    victim: KindId,
    target: HitTarget,
    body: &Block,
    binder: Option<LocalSlot>,
) -> bool {
    if binder.is_some_and(|slot| consumes(body, Some(slot))) {
        return true;
    }
    let kinds = &cx.typed.kinds;
    match target {
        HitTarget::Kind(k) => hitter_kills_itself(cx, &kinds[k.0 as usize], victim),
        HitTarget::Protocol(p) => kinds
            .iter()
            .filter(|h| h.conforms.iter().any(|c| c.protocol == p))
            .any(|h| hitter_kills_itself(cx, h, victim)),
    }
}

pub(crate) fn check(cx: &Ctx<'_>) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for u in walk::units(cx) {
        let (Owner::Kind(k), Some(h)) = (u.owner, u.handler) else {
            continue;
        };
        let Trigger::Hit { target, binder } = h.trigger else {
            continue;
        };
        let Some(w) = owned::first_wait(&u.body.block) else {
            continue;
        };
        if !cx.own(w.origin) || !consumed(cx, k, target, &u.body.block, binder.map(|b| b.slot)) {
            continue;
        }
        let line = cx.line(w.origin).to_string();
        out.push(
            cx.diag(
                Code::HandlerWaits,
                w.origin,
                &[
                    ("handler", &walk::handler_name(cx, h)),
                    ("wait", w.text(cx)),
                    ("line", &line),
                ],
            )
            .with_item(u.label.clone()),
        );
    }
    out
}
