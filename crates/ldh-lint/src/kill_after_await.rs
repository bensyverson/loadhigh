//! L-KILL-AFTER-AWAIT (08 ▸ Lint catalog): an actor's `when` or `on hit`
//! handler that awaits and then kills itself keeps the trigger true
//! through the wait, so the kill comes late.
//!
//! Reach: each `when` and `on hit` handler of an actor, at the first
//! `kill` (of itself) that some path through the body reaches after an
//! `await` (a statement, or an `await` inside one); a kill on a branch
//! apart from the await follows nothing. Paths are the body's blocks in
//! order, either arm of a branch that does not leave (an arm ending in
//! `return`, `break`, `continue`, `goto` or `kill`, and a `guard`'s else,
//! carries nothing to what follows), and a loop's body once, so a kill
//! before an await in a loop's next pass is not judged. Silent where the
//! body, before that await, writes a field the handler's trigger or
//! guard reads (the remedy's dying field). `kill b` of another actor is
//! not 08's row.

use std::collections::HashSet;

use ldh_diag::{Code, Diagnostic};
use ldh_ir::ast::{Block, FieldIx, KillTarget, Origin, Place, Stmt, StmtKind, Trigger};

use crate::Ctx;
use crate::owned::{self, Waited};
use crate::units::Owner;
use crate::walk::{self, Visit};

/// The first await on some path into each statement, and the first kill
/// found after one.
#[derive(Default)]
struct Scan {
    found: Option<(Origin, Waited)>,
}

impl Scan {
    /// Scans `b` entered with `awaited`; the await some path leaves with.
    fn block(&mut self, b: &Block, mut awaited: Option<Waited>) -> Option<Waited> {
        for s in b {
            awaited = self.stmt(s, awaited);
        }
        awaited
    }

    fn stmt(&mut self, s: &Stmt, awaited: Option<Waited>) -> Option<Waited> {
        if let StmtKind::Kill(KillTarget::SelfActor) = s.kind {
            if let Some(w) = awaited {
                self.found.get_or_insert((s.origin, w));
            }
            return awaited;
        }
        let subs = walk::sub_blocks(s);
        if subs.is_empty() {
            let here = owned::first_wait_in(s).filter(|w| w.awaits);
            return awaited.or(here);
        }
        // Some path leaves having awaited if one entered so or one arm did;
        // an arm that leaves (a `guard`'s else always does) carries nothing
        // to the statements after.
        let mut after = awaited;
        for b in subs {
            let out = self.block(b, awaited);
            if !owned::leaves(b) && !matches!(s.kind, StmtKind::Guard { .. }) {
                after = after.or(out);
            }
        }
        after
    }
}

/// The owner fields written before `before` in source order.
struct EarlyWrites<'f> {
    fields: &'f HashSet<FieldIx>,
    before: u32,
    found: bool,
}

impl<'a> Visit<'a> for EarlyWrites<'_> {
    fn write(&mut self, p: &'a Place) {
        if p.origin.span.start < self.before
            && owned::written_field(p).is_some_and(|f| self.fields.contains(&f))
        {
            self.found = true;
        }
    }
}

pub(crate) fn check(cx: &Ctx<'_>) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for u in walk::units(cx) {
        let (Owner::Kind(_), Some(h)) = (u.owner, u.handler) else {
            continue;
        };
        if !matches!(h.trigger, Trigger::When(_) | Trigger::Hit { .. }) {
            continue;
        }
        let mut scan = Scan::default();
        scan.block(&u.body.block, None);
        let Some((kill, w)) = scan.found else {
            continue;
        };
        if !cx.own(kill) {
            continue;
        }
        // The fields the trigger and the guard test.
        let tests: Vec<_> = match &h.trigger {
            Trigger::When(e) => std::iter::once(e).chain(h.when.as_ref()).collect(),
            _ => h.when.iter().collect(),
        };
        let fields: HashSet<FieldIx> = tests.iter().flat_map(|e| owned::fields_read(e)).collect();
        let mut early = EarlyWrites {
            fields: &fields,
            before: w.origin.span.start,
            found: false,
        };
        walk::block(&u.body.block, &mut early);
        if early.found {
            continue;
        }
        let call = w.text(cx).trim_start_matches("await").trim();
        let line = cx.line(kill).to_string();
        out.push(
            cx.diag(
                Code::KillAfterAwait,
                kill,
                &[
                    ("line", &line),
                    ("call", call),
                    ("handler", &walk::handler_name(cx, h)),
                ],
            )
            .with_item(u.label.clone()),
        );
    }
    out
}
