//! The writes to a handler's locals that infer_event_flow.rs joins: each
//! `let`, destructuring `let`, assignment, pattern, loop and array rule
//! binder, with the value it writes.

use super::super::resolve::{Res, Slot};
use super::super::stmt::{Block, Clause, Pattern, PatternKind, StmtKind};
use super::super::tree::{Expr, ExprKind, Place};
use super::Names;
use super::walk::{Seen, walk, walk_exprs};

/// A write of `value`, or of a part of it, into the local at `slot`.
pub(super) struct Write<'x, 'a> {
    pub slot: Slot,
    pub value: &'x Expr<'a>,
}

/// Every write to a local in `b`, of item `start` in file `file`.
pub(super) fn writes<'x, 'a>(
    b: &'x Block<'a>,
    names: &Names,
    (file, start): (u32, u32),
) -> Vec<Write<'x, 'a>> {
    let mut out: Vec<Write<'x, 'a>> = Vec::new();
    let bind = |p: &Pattern<'_>, value: &'x Expr<'a>, out: &mut Vec<Write<'x, 'a>>| {
        let mut slots = Vec::new();
        pattern_slots(p, names, (file, start), &mut slots);
        out.extend(slots.into_iter().map(|slot| Write { slot, value }));
    };
    let clauses = |cs: &'x [Clause<'a>], out: &mut Vec<Write<'x, 'a>>| {
        for c in cs {
            if let Clause::Let {
                pattern,
                value: Some(v),
                ..
            } = c
            {
                bind(pattern, v, out);
            }
        }
    };
    walk(b, false, |seen| {
        let Seen::Stmt(s) = seen else { return };
        match &s.kind {
            StmtKind::Let {
                pattern,
                value: Some(v),
                ..
            } => bind(pattern, v, &mut out),
            StmtKind::Destructure { binders, values } => {
                for (p, v) in binders.iter().zip(values) {
                    bind(p, v, &mut out);
                }
            }
            StmtKind::Assign { place, value }
            | StmtKind::Set {
                place,
                value: Some(value),
            } => {
                if let Some(slot) = place_slot(place, names) {
                    out.push(Write { slot, value });
                }
            }
            StmtKind::If { branches, .. } => {
                for br in branches {
                    clauses(&br.clauses, &mut out);
                }
            }
            StmtKind::Guard { clauses: cs, .. } => clauses(cs, &mut out),
            StmtKind::Match {
                scrutinee: Some(v),
                arms,
            } => {
                for p in arms.iter().filter_map(|a| a.pattern.as_ref()) {
                    bind(p, v, &mut out);
                }
            }
            StmtKind::For {
                pattern: Some(p),
                iterable: Some(v),
                ..
            } => bind(p, v, &mut out),
            _ => {}
        }
    });
    walk_exprs(b, |e| {
        if let ExprKind::Rule {
            binder: Some(id),
            lo,
            hi,
            ..
        } = &e.kind
            && let Some(&slot) = names.binders.get(&(file, id.span.start, id.span.end))
        {
            out.push(Write { slot, value: lo });
            out.push(Write { slot, value: hi });
        }
    });
    out
}

/// The slots pattern `p` binds, of item `start` in file `file`.
fn pattern_slots(p: &Pattern<'_>, names: &Names, (file, start): (u32, u32), out: &mut Vec<Slot>) {
    let mut stack = vec![p];
    while let Some(p) = stack.pop() {
        match &p.kind {
            PatternKind::Name(id) => {
                out.extend(
                    names
                        .binders
                        .get(&(file, id.span.start, id.span.end))
                        .copied(),
                );
            }
            PatternKind::Temp(t) => out.extend(names.temps.get(&(file, start, t.0)).copied()),
            PatternKind::Path { subs, .. } | PatternKind::Member { subs, .. } => {
                stack.extend(subs.iter().flatten());
            }
            PatternKind::Tuple(subs) => stack.extend(subs),
            PatternKind::Wildcard | PatternKind::Keyword(_) | PatternKind::Literal(_) => {}
        }
    }
}

/// The local a write to place `p` stands on, if its base is one.
fn place_slot(p: &Place<'_>, names: &Names) -> Option<Slot> {
    match names.by_origin.get(&p.origin)? {
        Res::Local(s) | Res::Temp(s) => Some(*s),
        _ => None,
    }
}
