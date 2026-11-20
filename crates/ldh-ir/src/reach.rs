//! The statements a block's code can run: its own ([`visit`]), and those
//! of every `proc`, `fn` and task body it calls, through any chain of
//! calls. The lowering inlines some procs' bodies as the caller's own
//! statements, lowers others once as K1 routines in the caller's scenes,
//! and runs a task's at its `await`, so what code can do in a scene
//! (spawn a kind, reach a suspend site) is what the trails reach through
//! calls, not only what they hold (review rv129 F1). A call in a default
//! that a construction or call leaves out is reached as the statement's
//! own (review rv159 L2). Moved here from ldh-lower (reach.rs) so the
//! checker's W-KIND-NEVER-SPAWNED and the lowering's slot groups read one
//! walk (question 810 (b); [`crate::spawns`]).

use crate::ast::{
    self, Arg, CallableDecl, CallableId, Callee, Clause, ExprKind, StmtKind, TemplatePart,
};

/// Every statement of a block and its nested blocks, in order.
pub fn visit(block: &ast::Block, f: &mut dyn FnMut(&ast::Stmt)) {
    for s in block {
        f(s);
        match &s.kind {
            StmtKind::If {
                then, otherwise, ..
            } => {
                visit(then, f);
                if let Some(o) = otherwise {
                    visit(o, f);
                }
            }
            StmtKind::Guard { otherwise, .. } => visit(otherwise, f),
            StmtKind::Match { arms, .. } => arms.iter().for_each(|a| visit(&a.body, f)),
            StmtKind::While { body, .. }
            | StmtKind::Repeat { body, .. }
            | StmtKind::For { body, .. }
            | StmtKind::Suspend { body, .. }
            | StmtKind::AllowTear(body)
            | StmtKind::Cut { body, .. } => visit(body, f),
            StmtKind::Race { branches, finally } | StmtKind::Par { branches, finally } => {
                branches.iter().for_each(|b| visit(b, f));
                if let Some(b) = finally {
                    visit(b, f);
                }
            }
            StmtKind::Spawn {
                otherwise: Some(b), ..
            } => visit(b, f),
            _ => {}
        }
    }
}

/// The expression a left-out argument's default stands for (a record
/// field's, a union payload field's or a parameter's), elaborated in its
/// declaration's scope.
pub fn default_of<'p>(p: &'p ast::Program, d: &ast::DefaultOf) -> Option<&'p ast::Expr> {
    match d {
        ast::DefaultOf::Field(r, f) => p.records[r.index()].fields[f.index()].default.as_ref(),
        ast::DefaultOf::Param(c, i) => p.callables[c.index()].params[i.index()].default.as_ref(),
        ast::DefaultOf::Payload(u, v, f) => p.unions[u.index()].variants[v.index()].fields
            [f.index()]
        .default
        .as_ref(),
    }
}

/// Every statement `block` can run: its own, then each callee's body,
/// entered once per call site where `per_site` says so (the lowering's
/// inlined procs and tasks, each copy's suspend site its own bit), else
/// once in all (a K1 routine or a `fn`, lowered once), so a diamond of
/// routines costs a walk per routine, not one per path to it. The call
/// graph is acyclic (04 §5); a callee already on the chain of calls is
/// not entered again.
pub fn visit_reach(
    p: &ast::Program,
    block: &ast::Block,
    per_site: &dyn Fn(&CallableDecl) -> bool,
    f: &mut dyn FnMut(&ast::Stmt),
) {
    Reach::new(p, per_site).walk(block, f);
}

/// The callables `block`'s code reaches through any chain of calls, each
/// once, in the order the walk enters them (for the tests).
pub fn reached_callables(p: &ast::Program, block: &ast::Block) -> Vec<CallableId> {
    let mut chain = Vec::new();
    let mut out = Vec::new();
    reach_calls(p, block, &mut chain, &mut out);
    out
}

fn reach_calls(
    p: &ast::Program,
    block: &ast::Block,
    chain: &mut Vec<CallableId>,
    out: &mut Vec<CallableId>,
) {
    let mut callees = Vec::new();
    visit(block, &mut |s| stmt_calls(p, s, &mut callees));
    for id in callees {
        if chain.contains(&id) || out.contains(&id) {
            continue;
        }
        out.push(id);
        chain.push(id);
        reach_calls(p, &p.callables[id.index()].body.block, chain, out);
        chain.pop();
    }
}

/// A walk through calls that may span several blocks: a callee entered
/// once in all (not `per_site`) is not entered again by a later block.
pub struct Reach<'p, 'f> {
    p: &'p ast::Program,
    per_site: &'f dyn Fn(&CallableDecl) -> bool,
    /// The callables whose bodies the walk is inside.
    chain: Vec<CallableId>,
    /// By callable: one entered once in all, already entered.
    entered: Vec<bool>,
}

impl<'p, 'f> Reach<'p, 'f> {
    pub fn new(p: &'p ast::Program, per_site: &'f dyn Fn(&CallableDecl) -> bool) -> Self {
        Reach {
            p,
            per_site,
            chain: Vec::new(),
            entered: vec![false; p.callables.len()],
        }
    }

    /// Every statement `block` can run, as [`visit_reach`] says.
    pub fn walk(&mut self, block: &ast::Block, f: &mut dyn FnMut(&ast::Stmt)) {
        let p = self.p;
        let mut callees = Vec::new();
        visit(block, &mut |s| {
            f(s);
            stmt_calls(p, s, &mut callees);
        });
        self.enter(callees, f);
    }

    /// Every statement the calls in expression `e` can run (a field's
    /// default, run where an actor is spawned or a scene starts).
    pub fn walk_expr(&mut self, e: &ast::Expr, f: &mut dyn FnMut(&ast::Stmt)) {
        let mut callees = Vec::new();
        Calls {
            p: self.p,
            out: &mut callees,
            seen: Vec::new(),
        }
        .expr(e);
        self.enter(callees, f);
    }

    fn enter(&mut self, callees: Vec<CallableId>, f: &mut dyn FnMut(&ast::Stmt)) {
        let p = self.p;
        for id in callees {
            if self.chain.contains(&id) {
                continue;
            }
            let decl = &p.callables[id.index()];
            if !(self.per_site)(decl) {
                if self.entered[id.index()] {
                    continue;
                }
                self.entered[id.index()] = true;
            }
            self.chain.push(id);
            self.walk(&decl.body.block, f);
            self.chain.pop();
        }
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
pub fn stmt_roots(s: &ast::Stmt) -> Vec<&ast::Expr> {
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
                if let Some(x) = default_of(self.p, d) {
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
pub fn expr_children(e: &ast::Expr) -> Vec<&ast::Expr> {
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
