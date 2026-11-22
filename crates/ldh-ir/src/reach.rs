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

use std::collections::HashSet;

use crate::ast::{
    self, Arg, CallableDecl, CallableId, Callee, Clause, ExprKind, ForSource, KillTarget,
    MenuOption, MenuSource, Music, PlaceBase, PlaceSeg, Speed, StmtKind, TemplatePart,
};

/// Every statement of a block and its nested blocks, in order.
pub fn visit<'a>(block: &'a ast::Block, f: &mut dyn FnMut(&'a ast::Stmt)) {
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

/// The callables `block` and its nested blocks call themselves, through
/// the defaults they leave out too, in order, one entry per call: the
/// edges of the call graph, for a walk over it that is not one per block.
pub fn direct_callees(p: &ast::Program, block: &ast::Block) -> Vec<CallableId> {
    own(p, block, &mut |_| {})
}

/// The callables `block`'s code reaches through any chain of calls, each
/// once, in the order the walk enters them (for the tests).
pub fn reached_callables(p: &ast::Program, block: &ast::Block) -> Vec<CallableId> {
    // A set, not a flag per callable: the lowering asks this per loop.
    let mut seen: HashSet<CallableId> = HashSet::new();
    let mut out = Vec::new();
    // Depth first, each callee's own callees before the next callee's, on
    // a stack of its own: a recursion overflowed the test thread's stack
    // on a chain of 6000 procs, and a scan of `out` per call went
    // quadratic (leaf `xskPjX`).
    let mut stack = vec![direct_callees(p, block).into_iter()];
    while let Some(rest) = stack.last_mut() {
        let Some(id) = rest.next() else {
            stack.pop();
            continue;
        };
        if !seen.insert(id) {
            continue;
        }
        out.push(id);
        stack.push(direct_callees(p, &p.callables[id.index()].body.block).into_iter());
    }
    out
}

/// A walk through calls that may span several blocks: a callee entered
/// once in all (not `per_site`) is not entered again by a later block.
pub struct Reach<'p, 'f> {
    p: &'p ast::Program,
    per_site: &'f dyn Fn(&CallableDecl) -> bool,
    /// By callable: whether the walk is inside its body.
    on_chain: Vec<bool>,
    /// By callable: one entered once in all, already entered.
    entered: Vec<bool>,
}

impl<'p, 'f> Reach<'p, 'f> {
    pub fn new(p: &'p ast::Program, per_site: &'f dyn Fn(&CallableDecl) -> bool) -> Self {
        Reach {
            p,
            per_site,
            on_chain: vec![false; p.callables.len()],
            entered: vec![false; p.callables.len()],
        }
    }

    /// Every statement `block` can run, as [`visit_reach`] says.
    pub fn walk(&mut self, block: &ast::Block, f: &mut dyn FnMut(&ast::Stmt)) {
        let callees = own(self.p, block, f);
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

    /// Each of `callees`' bodies in turn, each body's own callees entered
    /// before the next, depth first. A loop over a stack of the bodies the
    /// walk is inside, not a recursion: a chain of calls is as long as the
    /// program, and a frame a call overflowed the test thread's stack on a
    /// chain of 4000 procs (leaf `xskPjX`).
    fn enter(&mut self, callees: Vec<CallableId>, f: &mut dyn FnMut(&ast::Stmt)) {
        let p = self.p;
        // Each entered body's callees still to enter, and that body's
        // callable (None for `callees` themselves).
        let mut stack = vec![(callees.into_iter(), None::<CallableId>)];
        while let Some((rest, _)) = stack.last_mut() {
            let Some(id) = rest.next() else {
                if let Some((_, Some(done))) = stack.pop() {
                    self.on_chain[done.index()] = false;
                }
                continue;
            };
            if self.on_chain[id.index()] {
                continue;
            }
            let decl = &p.callables[id.index()];
            if !(self.per_site)(decl) {
                if self.entered[id.index()] {
                    continue;
                }
                self.entered[id.index()] = true;
            }
            self.on_chain[id.index()] = true;
            let next = own(p, &decl.body.block, f);
            stack.push((next.into_iter(), Some(id)));
        }
    }
}

/// Each statement of `block` and its nested blocks, given to `f` in
/// order, and the callables their own expressions call, in order.
fn own(p: &ast::Program, block: &ast::Block, f: &mut dyn FnMut(&ast::Stmt)) -> Vec<CallableId> {
    let mut callees = Vec::new();
    visit(block, &mut |s| {
        f(s);
        stmt_calls(p, s, &mut callees);
    });
    callees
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
        StmtKind::Let { value, .. } => roots.push(value),
        StmtKind::Assign { place, value } => {
            roots.push(value);
            roots.extend(place_exprs(place));
        }
        StmtKind::Destructure { bindings } => roots.extend(bindings.iter().map(|(_, v)| v)),
        StmtKind::Call(c) => roots.extend(call_exprs(c)),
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
        StmtKind::For { source, .. } => match source {
            ForSource::Range { from, to, .. } => roots.extend([from, to]),
            ForSource::Elements { source, .. } => roots.push(source),
            ForSource::Pool { pool, .. } => roots.push(pool),
            ForSource::Protocol { .. } | ForSource::Table { .. } => {}
        },
        StmtKind::Return(Some(x))
        | StmtKind::Play(x)
        | StmtKind::Kill(KillTarget::Actor(x))
        | StmtKind::Music(Music::Play(x)) => roots.push(x),
        StmtKind::Await(w) => roots.extend(wait_exprs(w)),
        StmtKind::Spawn { spawn, .. } => roots.extend(spawn.args.iter().map(|a| &a.value)),
        StmtKind::Emit { args, .. } => roots.extend(args),
        StmtKind::Wait(ast::WaitFor::Frames(x) | ast::WaitFor::Until(x)) => roots.push(x),
        StmtKind::Text(t) => {
            roots.extend([&t.text, &t.x, &t.y]);
            roots.extend(speed_expr(t.speed.as_ref()));
        }
        // Not scene code: a test's statements drive a built program and
        // are read by the harness (`TestStmt`).
        StmtKind::Error
        | StmtKind::Break
        | StmtKind::Continue
        | StmtKind::Return(None)
        | StmtKind::Wait(_)
        | StmtKind::Race { .. }
        | StmtKind::Par { .. }
        | StmtKind::Kill(KillTarget::SelfActor)
        | StmtKind::Goto { .. }
        | StmtKind::Cut { .. }
        | StmtKind::Suspend { .. }
        | StmtKind::AllowTear(_)
        | StmtKind::Music(Music::Stop | Music::Pause | Music::Rewind)
        | StmtKind::Anim(_)
        | StmtKind::Test(_) => {}
    }
    roots
}

/// A call's operand expressions: its by-value arguments, and the index
/// and receiver expressions inside the place of an `&p` argument
/// (`bump(&xs[Q().b])`).
fn call_exprs(c: &ast::Call) -> Vec<&ast::Expr> {
    let mut out = Vec::new();
    for a in &c.args {
        match a {
            Arg::Value(x) => out.push(x),
            Arg::Inout(p) => out.extend(place_exprs(p)),
        }
    }
    out
}

/// The expressions a place holds: the actor a field is of, and each index.
pub fn place_exprs(p: &ast::Place) -> Vec<&ast::Expr> {
    let mut out = Vec::new();
    if let PlaceBase::ActorField { actor, .. } = &p.base {
        out.push(&**actor);
    }
    for seg in &p.segs {
        if let PlaceSeg::Index { index, .. } = seg {
            out.push(&**index);
        }
    }
    out
}

/// A `speed n` option's expression.
fn speed_expr(s: Option<&Speed>) -> Option<&ast::Expr> {
    match s {
        Some(Speed::Frames(x)) => Some(x),
        Some(Speed::Max) | None => None,
    }
}

/// What a wait reads: a task call's operands, a `say`'s and a `dialog`'s
/// text and options, a fade's length, a menu's items and options.
fn wait_exprs(w: &ast::Wait) -> Vec<&ast::Expr> {
    match w {
        ast::Wait::Task(c) => call_exprs(c),
        ast::Wait::Say { text, speed } => std::iter::once(text)
            .chain(speed_expr(speed.as_ref()))
            .collect(),
        ast::Wait::Fade { frames, .. } => vec![frames],
        ast::Wait::Dialog { text, choice } => std::iter::once(text).chain(choice).collect(),
        ast::Wait::Menu(m) => {
            let mut out: Vec<&ast::Expr> = match &m.source {
                MenuSource::Items(xs) => xs.iter().collect(),
                MenuSource::Targets(x) => vec![x],
            };
            for o in &m.options {
                match o {
                    MenuOption::At { x, y } => out.extend([x, y]),
                    MenuOption::Disabled(xs) => out.extend(xs),
                    MenuOption::Start(x) => out.push(x),
                    MenuOption::Wrap | MenuOption::Axis(_) | MenuOption::Cursor(_) => {}
                }
            }
            out
        }
    }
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
        for x in call_exprs(c) {
            self.expr(x);
        }
    }

    fn wait(&mut self, w: &ast::Wait) {
        if let ast::Wait::Task(c) = w {
            self.call(c);
        } else {
            for x in wait_exprs(w) {
                self.expr(x);
            }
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

/// An expression's operands: a call's arguments (the places of its `&p`
/// ones included), what an `await` reads, a template's holes, and every
/// subexpression.
pub fn expr_children(e: &ast::Expr) -> Vec<&ast::Expr> {
    match &e.kind {
        ExprKind::Call(c) | ExprKind::ChainCall(c) => call_exprs(c),
        ExprKind::Await(w) => wait_exprs(w),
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
