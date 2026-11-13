//! A walk over one body's Core, by a loop (bodies nest as deep as the
//! source does): every statement in every nested block, and, where asked,
//! every `&place` argument in every expression. The two inferences that
//! stay read a body through it (part 12 ▸ Inference that stays): the
//! literal-only locals' scan (infer_locals.rs) and the `emit`s an event's
//! payload is inferred from (infer_events.rs).

use super::super::stmt::{ArmBody, Block, Clause, Stmt, StmtKind, WaitFor};
use super::super::tree::{Arg, Call, Callee, Expr, ExprKind, Place, Seg, TemplatePart, Wait};

/// What the walk shows its visitor.
pub(super) enum Seen<'x, 'a> {
    Stmt(&'x Stmt<'a>),
    /// An `&place` argument.
    Ref(&'x Place<'a>),
}

enum Next<'x, 'a> {
    Block(&'x Block<'a>),
    Stmt(&'x Stmt<'a>),
    Expr(&'x Expr<'a>),
    Arg(&'x Arg<'a>),
    Place(&'x Place<'a>),
}

/// Visits every statement of `b`, nested blocks included, in source order,
/// and every `&place` argument too when `refs`.
pub(super) fn walk<'x, 'a>(b: &'x Block<'a>, refs: bool, mut visit: impl FnMut(Seen<'x, 'a>)) {
    walk_all(b, refs, &mut visit, &mut |_| {});
}

/// Visits every expression in `b`'s statements, nested blocks and nested
/// expressions included: the binders an array rule introduces
/// (infer_event_flow.rs).
pub(super) fn walk_exprs<'x, 'a>(b: &'x Block<'a>, mut visit: impl FnMut(&'x Expr<'a>)) {
    walk_all(b, true, &mut |_| {}, &mut visit);
}

fn walk_all<'x, 'a>(
    b: &'x Block<'a>,
    refs: bool,
    visit: &mut impl FnMut(Seen<'x, 'a>),
    visit_expr: &mut impl FnMut(&'x Expr<'a>),
) {
    let mut stack = vec![Next::Block(b)];
    // Children are pushed in reverse, so they pop in source order.
    let mut kids: Vec<Next<'x, 'a>> = Vec::new();
    while let Some(n) = stack.pop() {
        match n {
            Next::Block(b) => kids.extend(b.stmts.iter().map(Next::Stmt)),
            Next::Stmt(s) => {
                visit(Seen::Stmt(s));
                stmt_kids(s, refs, &mut kids);
            }
            Next::Expr(e) => {
                visit_expr(e);
                expr_kids(e, &mut kids);
            }
            Next::Arg(a) => match a {
                Arg::Value(e) => kids.push(Next::Expr(e)),
                Arg::Ref(p) => {
                    visit(Seen::Ref(p));
                    kids.push(Next::Place(p));
                }
                Arg::Written { value, .. } => kids.push(Next::Arg(value)),
                Arg::Default { .. } | Arg::Missing { .. } => {}
            },
            Next::Place(p) => {
                for s in &p.segs {
                    if let Seg::Index(e) = s {
                        kids.push(Next::Expr(e));
                    }
                }
            }
        }
        stack.extend(kids.drain(..).rev());
    }
}

/// A direct part of an expression: a nested expression, or the place of a
/// `&place` argument (infer_event_flow.rs reads its base).
pub(super) enum Part<'x, 'a> {
    Expr(&'x Expr<'a>),
    Place(&'x Place<'a>),
}

/// `e`'s direct parts in source order, arguments unwrapped to their values
/// and places, into `out`.
pub(super) fn parts<'x, 'a>(e: &'x Expr<'a>, out: &mut Vec<Part<'x, 'a>>) {
    let mut kids: Vec<Next<'x, 'a>> = Vec::new();
    expr_kids(e, &mut kids);
    // An argument is unwrapped where it stands, so the order holds.
    let mut stack: Vec<Next<'x, 'a>> = kids.into_iter().rev().collect();
    while let Some(n) = stack.pop() {
        match n {
            Next::Expr(x) => out.push(Part::Expr(x)),
            Next::Place(p) => out.push(Part::Place(p)),
            Next::Arg(a) => match a {
                Arg::Value(x) => out.push(Part::Expr(x)),
                Arg::Ref(p) => out.push(Part::Place(p)),
                Arg::Written { value, .. } => stack.push(Next::Arg(value)),
                Arg::Default { .. } | Arg::Missing { .. } => {}
            },
            Next::Block(_) | Next::Stmt(_) => {}
        }
    }
}

/// `p`'s index expressions, in source order.
pub(super) fn place_indices<'x, 'a>(p: &'x Place<'a>) -> impl Iterator<Item = &'x Expr<'a>> {
    p.segs.iter().filter_map(|s| match s {
        Seg::Index(e) => Some(e),
        _ => None,
    })
}

/// `s`'s blocks, and its expressions when `refs`.
fn stmt_kids<'x, 'a>(s: &'x Stmt<'a>, refs: bool, kids: &mut Vec<Next<'x, 'a>>) {
    let e = |x: &'x Expr<'a>, kids: &mut Vec<Next<'x, 'a>>| {
        if refs {
            kids.push(Next::Expr(x));
        }
    };
    match &s.kind {
        StmtKind::Let { value, .. } => value.iter().for_each(|v| e(v, kids)),
        StmtKind::Destructure { values, .. } => values.iter().for_each(|v| e(v, kids)),
        StmtKind::Assign { place, value }
        | StmtKind::Set {
            place,
            value: Some(value),
        } => {
            if refs {
                kids.push(Next::Place(place));
            }
            e(value, kids);
        }
        StmtKind::Set { place, value: None } => {
            if refs {
                kids.push(Next::Place(place));
            }
        }
        StmtKind::Call(c) => {
            if refs {
                call_kids(c, kids);
            }
        }
        StmtKind::If {
            branches,
            else_block,
        } => {
            for br in branches {
                clauses(&br.clauses, refs, kids);
                kids.push(Next::Block(&br.block));
            }
            kids.extend(else_block.iter().map(Next::Block));
        }
        StmtKind::Guard {
            clauses: cs,
            else_block,
        } => {
            clauses(cs, refs, kids);
            kids.extend(else_block.iter().map(Next::Block));
        }
        StmtKind::Match { scrutinee, arms } => {
            scrutinee.iter().for_each(|v| e(v, kids));
            for a in arms {
                a.guard.iter().for_each(|v| e(v, kids));
                match &a.body {
                    ArmBody::Block(b) => kids.push(Next::Block(b)),
                    ArmBody::Value(v) => e(v, kids),
                    ArmBody::Missing => {}
                }
            }
        }
        StmtKind::While { cond, max, body } => {
            e(cond, kids);
            max.iter().for_each(|v| e(v, kids));
            kids.push(Next::Block(body));
        }
        StmtKind::Repeat { count, body } => {
            count.iter().for_each(|v| e(v, kids));
            kids.push(Next::Block(body));
        }
        StmtKind::For { iterable, body, .. } => {
            iterable.iter().for_each(|v| e(v, kids));
            kids.push(Next::Block(body));
        }
        StmtKind::Return(v) | StmtKind::Kill(v) => v.iter().for_each(|v| e(v, kids)),
        StmtKind::Wait(WaitFor::Frames(v) | WaitFor::Until(v)) => {
            v.iter().for_each(|v| e(v, kids));
        }
        StmtKind::Await(w) => {
            if refs {
                wait_kids(w, kids);
            }
        }
        StmtKind::Race {
            blocks, finally, ..
        } => {
            kids.extend(blocks.iter().map(Next::Block));
            kids.extend(finally.iter().map(Next::Block));
        }
        StmtKind::Spawn { spawn, else_block } => {
            if refs {
                kids.extend(spawn.args.iter().map(|a| Next::Arg(&a.value)));
            }
            kids.extend(else_block.iter().map(Next::Block));
        }
        StmtKind::Emit { args, .. } => {
            if refs {
                kids.extend(args.iter().map(Next::Arg));
            }
        }
        StmtKind::Suspend { body, .. } | StmtKind::AllowTear(body) => kids.push(Next::Block(body)),
        StmtKind::Form {
            operands, blocks, ..
        } => {
            operands.iter().for_each(|v| e(v, kids));
            kids.extend(blocks.iter().map(Next::Block));
        }
        StmtKind::Break | StmtKind::Continue | StmtKind::Yield | StmtKind::Wait(_) => {}
    }
}

fn clauses<'x, 'a>(cs: &'x [Clause<'a>], refs: bool, kids: &mut Vec<Next<'x, 'a>>) {
    if !refs {
        return;
    }
    for c in cs {
        match c {
            Clause::Test(e) => kids.push(Next::Expr(e)),
            Clause::Let { value, .. } => kids.extend(value.iter().map(Next::Expr)),
        }
    }
}

fn call_kids<'x, 'a>(c: &'x Call<'a>, kids: &mut Vec<Next<'x, 'a>>) {
    match &c.callee {
        Callee::Expr(e) => kids.push(Next::Expr(e)),
        Callee::Place(p) => kids.push(Next::Place(p)),
    }
    kids.extend(c.args.iter().chain(&c.unbound).map(Next::Arg));
}

fn wait_kids<'x, 'a>(w: &'x Wait<'a>, kids: &mut Vec<Next<'x, 'a>>) {
    match w {
        Wait::Call(c) => call_kids(c, kids),
        Wait::Form { operands, .. } => kids.extend(operands.iter().map(Next::Expr)),
    }
}

fn expr_kids<'x, 'a>(e: &'x Expr<'a>, kids: &mut Vec<Next<'x, 'a>>) {
    match &e.kind {
        ExprKind::Template(parts) => {
            for p in parts {
                if let TemplatePart::Hole { expr: Some(x), .. } = p {
                    kids.push(Next::Expr(x));
                }
            }
        }
        ExprKind::Field(x, _)
        | ExprKind::OptField(x, _)
        | ExprKind::MapOf(x)
        | ExprKind::Unary(_, x)
        | ExprKind::Cast(_, x, _) => kids.push(Next::Expr(x)),
        ExprKind::Is { subject, .. } => kids.push(Next::Expr(subject)),
        ExprKind::Index(a, b) | ExprKind::Coalesce(a, b) | ExprKind::Binary(_, a, b) => {
            kids.push(Next::Expr(a));
            kids.push(Next::Expr(b));
        }
        ExprKind::If(c, a, b) => {
            kids.push(Next::Expr(c));
            kids.push(Next::Expr(a));
            kids.push(Next::Expr(b));
        }
        ExprKind::Call(c) => call_kids(c, kids),
        ExprKind::Tuple(xs) | ExprKind::List(xs) => kids.extend(xs.iter().map(Next::Expr)),
        ExprKind::Rule { lo, hi, body, .. } => {
            kids.push(Next::Expr(lo));
            kids.push(Next::Expr(hi));
            kids.push(Next::Expr(body));
        }
        ExprKind::Spawn(s) => kids.extend(s.args.iter().map(|a| Next::Arg(&a.value))),
        ExprKind::Await(w) => wait_kids(w, kids),
        ExprKind::Lit(..)
        | ExprKind::Folded(_)
        | ExprKind::Name(_)
        | ExprKind::Builtin(_)
        | ExprKind::Temp(_)
        | ExprKind::SceneMap
        | ExprKind::Member(_)
        | ExprKind::TooDeep
        | ExprKind::Missing => {}
    }
}
