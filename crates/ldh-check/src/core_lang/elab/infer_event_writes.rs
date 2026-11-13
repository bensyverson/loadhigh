//! The writes to a handler's locals that infer_event_flow.rs joins: each
//! `let`, destructuring `let`, assignment, pattern, loop and array rule
//! binder, with how its value reaches the local.

use super::super::resolve::{Res, Slot};
use super::super::stmt::{Block, Clause, Pattern, PatternKind, StmtKind};
use super::super::tree::{Expr, ExprKind, Place};
use super::Names;
use super::walk::{Seen, walk, walk_exprs};

/// How a write's value reaches its local.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum How {
    /// As it is: `let t = v`, `t = v`.
    Value,
    /// By a form that does not pass it through (a typed `let`, a pattern,
    /// a loop or a rule's binder): a non-plain read of what it touches.
    Bind,
    /// Into a part of the local (`t[0] = v`, `t.x = v`): the local's type
    /// stays, but it now holds what `v` touches.
    Update,
}

pub(super) struct Write<'x, 'a> {
    pub slot: Slot,
    pub value: &'x Expr<'a>,
    pub how: How,
}

/// Every write to a local in `b`, of item `start` in file `file`, and
/// the slots an `if let NAME` or `guard let NAME` narrows.
pub(super) fn writes<'x, 'a>(
    b: &'x Block<'a>,
    names: &Names,
    (file, start): (u32, u32),
) -> (Vec<Write<'x, 'a>>, Vec<Slot>) {
    let slot_of =
        |p: &Pattern<'_>, out: &mut Vec<Slot>| pattern_slots(p, names, (file, start), out);
    let mut out: Vec<Write<'x, 'a>> = Vec::new();
    let mut narrowed = Vec::new();
    let bind = |p: &Pattern<'_>, v: &'x Expr<'a>, how: How, out: &mut Vec<Write<'x, 'a>>| {
        let mut slots = Vec::new();
        slot_of(p, &mut slots);
        // A pattern that is more than one name binds parts of the value.
        let how = match p.kind {
            PatternKind::Name(_) | PatternKind::Temp(_) => how,
            _ => How::Bind,
        };
        out.extend(slots.into_iter().map(|slot| Write {
            slot,
            value: v,
            how,
        }));
    };
    let clauses = |cs: &'x [Clause<'a>], out: &mut Vec<Write<'x, 'a>>, narrowed: &mut Vec<Slot>| {
        for c in cs {
            match c {
                Clause::Let {
                    pattern,
                    value: Some(v),
                    unwrap_in_place: false,
                    ..
                } => bind(pattern, v, How::Bind, out),
                Clause::Let {
                    value: Some(v),
                    unwrap_in_place: true,
                    ..
                } => {
                    if let Some(Res::Local(s) | Res::Temp(s)) = names.by_origin.get(&v.origin) {
                        narrowed.push(*s);
                    }
                }
                _ => {}
            }
        }
    };
    walk(b, false, |seen| {
        let Seen::Stmt(s) = seen else { return };
        match &s.kind {
            StmtKind::Let {
                pattern,
                ty,
                value: Some(v),
                ..
            } => {
                let how = if ty.is_some() { How::Bind } else { How::Value };
                bind(pattern, v, how, &mut out);
            }
            StmtKind::Destructure { binders, values } => {
                for (p, v) in binders.iter().zip(values) {
                    bind(p, v, How::Value, &mut out);
                }
            }
            StmtKind::Assign { place, value }
            | StmtKind::Set {
                place,
                value: Some(value),
            } => {
                if let Some(slot) = place_slot(place, names) {
                    let how = if place.segs.is_empty() {
                        How::Value
                    } else {
                        How::Update
                    };
                    out.push(Write { slot, value, how });
                }
            }
            StmtKind::If { branches, .. } => {
                for br in branches {
                    clauses(&br.clauses, &mut out, &mut narrowed);
                }
            }
            StmtKind::Guard { clauses: cs, .. } => clauses(cs, &mut out, &mut narrowed),
            StmtKind::Match {
                scrutinee: Some(v),
                arms,
            } => {
                for p in arms.iter().filter_map(|a| a.pattern.as_ref()) {
                    bind(p, v, How::Bind, &mut out);
                }
            }
            StmtKind::For {
                pattern: Some(p),
                iterable: Some(v),
                ..
            } => bind(p, v, How::Bind, &mut out),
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
            out.push(Write {
                slot,
                value: lo,
                how: How::Bind,
            });
            out.push(Write {
                slot,
                value: hi,
                how: How::Bind,
            });
        }
    });
    (out, narrowed)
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
