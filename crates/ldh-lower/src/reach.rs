//! The statements a block's code can run: its own (statics.rs ▸ visit),
//! and those of every `proc`, `fn` and task body it calls, through any
//! chain of calls. An inlined proc's body runs as the caller's own
//! statements (stmts.rs ▸ call_stmt), a K1 routine's in the caller's
//! scenes (routines.rs), and a task's at its `await` (tasks.rs), so what
//! code can do in a scene (spawn a kind, reach a suspend site) is what
//! the trails reach through calls, not only what they hold (review rv129
//! F1). A call in a default that a construction or call leaves out is
//! reached as the statement's own (review rv159 L2).

use ldh_ir::ast::{
    self, Arg, CallableId, CallableKind, Callee, Clause, ExprKind, StmtKind, TemplatePart,
};

use crate::statics::visit;

/// Every statement `block` can run, as the lowering lowers them: an
/// inlined proc's and a task's body once per call site (each copy's
/// suspend site is its own bit), a K1 routine's or a `fn`'s once in all,
/// since each is lowered once (routines.rs), so a diamond of routines
/// costs a walk per routine, not one per path to it. A routine or `fn`
/// holds no suspend site (code.rs refuses a `suspend` in one, and a `fn`
/// is pure), so nothing counted per site comes from a body entered once.
/// The call graph is acyclic (04 §5); a callee already on the chain of
/// calls is not entered again.
pub(crate) fn visit_reach(p: &ast::Program, block: &ast::Block, f: &mut dyn FnMut(&ast::Stmt)) {
    let mut w = Walk {
        chain: Vec::new(),
        entered: vec![false; p.callables.len()],
    };
    reach(p, block, f, &mut w);
}

/// The callables `block`'s code reaches through any chain of calls, each
/// once, in the order the walk enters them (for the tests).
pub fn reached_callables(p: &ast::Program, block: &ast::Block) -> Vec<CallableId> {
    let mut w = Walk {
        chain: Vec::new(),
        entered: vec![false; p.callables.len()],
    };
    let mut out = Vec::new();
    reach_calls(p, block, &mut w, &mut out);
    out
}

fn reach_calls(p: &ast::Program, block: &ast::Block, w: &mut Walk, out: &mut Vec<CallableId>) {
    let mut callees = Vec::new();
    visit(block, &mut |s| stmt_calls(p, s, &mut callees));
    for id in callees {
        if w.chain.contains(&id) || out.contains(&id) {
            continue;
        }
        out.push(id);
        w.chain.push(id);
        reach_calls(p, &p.callables[id.index()].body.block, w, out);
        w.chain.pop();
    }
}

struct Walk {
    /// The callables whose bodies the walk is inside.
    chain: Vec<CallableId>,
    /// By callable: a routine or `fn` already entered.
    entered: Vec<bool>,
}

fn reach(p: &ast::Program, block: &ast::Block, f: &mut dyn FnMut(&ast::Stmt), w: &mut Walk) {
    let mut callees = Vec::new();
    visit(block, &mut |s| {
        f(s);
        stmt_calls(p, s, &mut callees);
    });
    for id in callees {
        if w.chain.contains(&id) {
            continue;
        }
        let decl = &p.callables[id.index()];
        let per_site = decl.kind == CallableKind::Task || crate::frames::inlined(decl);
        if !per_site {
            if w.entered[id.index()] {
                continue;
            }
            w.entered[id.index()] = true;
        }
        w.chain.push(id);
        reach(p, &decl.body.block, f, w);
        w.chain.pop();
    }
}

/// The callables a statement's own expressions call (not its nested
/// blocks', which `visit` reaches as statements), through every default
/// they leave out too: a record field's, a union payload field's or a
/// parameter's, which runs where its construction or call leaves it out
/// and may call a `proc` or a `fn` (03 ▸ Records; review rv159 L2).
fn stmt_calls(p: &ast::Program, s: &ast::Stmt, out: &mut Vec<CallableId>) {
    let mut c = Calls {
        p,
        out,
        seen: Vec::new(),
    };
    match &s.kind {
        StmtKind::Call(call) => c.call(call),
        StmtKind::Await(w) => c.wait(w),
        _ => {
            for x in stmt_roots(s) {
                c.expr(x);
            }
        }
    }
}

/// A statement's own expressions (not its nested blocks'): a call
/// statement's by-value arguments and an `await`ed task's included.
pub(crate) fn stmt_roots(s: &ast::Stmt) -> Vec<&ast::Expr> {
    let mut roots: Vec<&ast::Expr> = Vec::new();
    match &s.kind {
        StmtKind::Let { value, .. } | StmtKind::Assign { value, .. } => roots.push(value),
        StmtKind::Destructure { bindings } => roots.extend(bindings.iter().map(|(_, v)| v)),
        StmtKind::Call(c) => roots.extend(call_args(c)),
        StmtKind::If { clauses, .. } | StmtKind::Guard { clauses, .. } => {
            roots.extend(clauses.iter().map(|c| match c {
                Clause::Test(x) | Clause::Let { value: x, .. } => x,
            }));
        }
        StmtKind::Match { scrutinee, arms } => {
            roots.push(scrutinee);
            roots.extend(arms.iter().filter_map(|a| a.guard.as_ref()));
        }
        StmtKind::While { cond, max, .. } => {
            roots.push(cond);
            roots.extend(max);
        }
        StmtKind::Repeat { count, .. } => roots.push(count),
        StmtKind::Return(Some(x)) | StmtKind::Play(x) => roots.push(x),
        StmtKind::Await(ast::Wait::Task(c)) => roots.extend(call_args(c)),
        StmtKind::Spawn { spawn, .. } => roots.extend(spawn.args.iter().map(|a| &a.value)),
        StmtKind::Emit { args, .. } => roots.extend(args),
        StmtKind::Wait(ast::WaitFor::Frames(x) | ast::WaitFor::Until(x)) => roots.push(x),
        StmtKind::Text(t) => roots.extend([&t.text, &t.x, &t.y]),
        _ => {}
    }
    roots
}

/// A call's by-value arguments.
fn call_args(c: &ast::Call) -> impl Iterator<Item = &ast::Expr> {
    c.args.iter().filter_map(|a| match a {
        Arg::Value(x) => Some(x),
        Arg::Inout(_) => None,
    })
}

/// A statement's calls as they are collected: each default is followed
/// once, however many constructions leave it out.
struct Calls<'a, 'p> {
    p: &'p ast::Program,
    out: &'a mut Vec<CallableId>,
    seen: Vec<ast::DefaultOf>,
}

impl Calls<'_, '_> {
    fn call(&mut self, c: &ast::Call) {
        if let Callee::Fn(id) | Callee::Proc(id) | Callee::Task(id) = c.callee {
            self.out.push(id);
        }
        for x in call_args(c) {
            self.expr(x);
        }
    }

    fn wait(&mut self, w: &ast::Wait) {
        if let ast::Wait::Task(c) = w {
            self.call(c);
        }
    }

    fn expr(&mut self, e: &ast::Expr) {
        match &e.kind {
            ExprKind::Call(c) | ExprKind::ChainCall(c) => self.call(c),
            ExprKind::Await(w) => self.wait(w),
            ExprKind::Default(d) => {
                if self.seen.contains(d) {
                    return;
                }
                self.seen.push(*d);
                if let Some(x) = crate::composite::default_of(self.p, d) {
                    self.expr(x);
                }
            }
            _ => {
                for x in expr_children(e) {
                    self.expr(x);
                }
            }
        }
    }
}

/// An expression's operands: a call's by-value arguments, an `await`ed
/// task's, a template's holes, and every subexpression.
pub(crate) fn expr_children(e: &ast::Expr) -> Vec<&ast::Expr> {
    match &e.kind {
        ExprKind::Call(c) | ExprKind::ChainCall(c) => call_args(c).collect(),
        ExprKind::Await(w) => match &**w {
            ast::Wait::Task(c) => call_args(c).collect(),
            _ => Vec::new(),
        },
        ExprKind::Spawn(sp) => sp.args.iter().map(|a| &a.value).collect(),
        ExprKind::Template(parts) => parts
            .iter()
            .filter_map(|p| match p {
                TemplatePart::Hole { value, .. } => Some(value),
                TemplatePart::Text(_) => None,
            })
            .collect(),
        ExprKind::Field { base, .. }
        | ExprKind::OptField { base, .. }
        | ExprKind::Alive(base)
        | ExprKind::OptAlive(base)
        | ExprKind::Unary { operand: base, .. }
        | ExprKind::Convert { value: base, .. }
        | ExprKind::Is { value: base, .. } => vec![base],
        ExprKind::Index { base: a, index: b }
        | ExprKind::Coalesce {
            value: a,
            default: b,
        }
        | ExprKind::Binary { lhs: a, rhs: b, .. }
        | ExprKind::Vector { x: a, y: b } => vec![a, b],
        ExprKind::If {
            cond,
            then,
            otherwise,
        } => vec![cond, then, otherwise],
        ExprKind::Record { fields: xs, .. }
        | ExprKind::Variant { payload: xs, .. }
        | ExprKind::Array(xs) => xs.iter().collect(),
        ExprKind::ArrayRule {
            from, to, element, ..
        } => vec![from, to, element],
        _ => Vec::new(),
    }
}
