//! D-REF-ACROSS-WAIT (03 ▸ Actor references): a non-optional reference to
//! a kind that can be killed may not be used after a wait it was held
//! across. A kind can be killed when some `kill` names it (or a protocol
//! it conforms to, the root `Actor` included, which every kind conforms to
//! and none lists: symbols.rs ▸ KindSig::conforms_to). The other way a kind is killed, a spawn from a
//! streamed map's legend, needs the map's size against the screen, which
//! the asset stage gives; until then it is a missed check.
//!
//! The references followed: `let` and `var` locals, `for` and `if let`
//! binders, an `on hit K as b` binder, and a task's parameters, each a
//! kind or a protocol. Branches (`if`, `match`, `race`, `par`) each start
//! from the state before them, and after them a reference is held when any
//! branch held it.

use std::collections::HashMap;

use ldh_syntax::NodeKind;
use ldh_syntax::ast::{Block, Clause, LetClause, Node, Pattern, PatternShape, Stmt, StmtKind};

use super::body::{Body, BodyKind};
use super::callables::Context;
use super::facts::Waits;
use super::held::Scope;
use super::local::{Killed, Local};
use super::walk::{NodeId, id, preorder_depth};
use crate::program::{CheckedProgram, NodeKey};
use crate::ty::Ty;

/// Each killable kind, with the file and offset of a `kill` of it.
pub(crate) type Killable = HashMap<String, (usize, usize)>;

pub(crate) fn killable(
    program: &CheckedProgram<'_>,
    bodies: &[Body<'_>],
    locals: &[Local<'_>],
) -> Killable {
    let mut out = Killable::new();
    for (b, l) in bodies.iter().zip(locals) {
        let members = super::pool_members::Members::of(program, b);
        for (k, n) in &l.kills {
            let kinds: Vec<&str> = match k {
                Killed::Kind(k) => vec![k.as_str()],
                // In a callee taking `pool Actor`, a kill of a member of
                // that pool is a kill in that parameter, attributed at each
                // call to the pool passed (03 ▸ Pool parameters, Revision
                // 139; pool_kills.rs), not a kill of every kind; a kill of
                // any other `Actor` is one (review rv68b F1).
                Killed::Protocol(p)
                    if p == super::pool_kills::ROOT_PROTOCOL && members.killed(*n) =>
                {
                    Vec::new()
                }
                Killed::Protocol(p) => program
                    .symbols
                    .kinds
                    .iter()
                    .filter(|(_, s)| s.conforms_to(p))
                    .map(|(k, _)| *k)
                    .collect(),
            };
            for k in kinds {
                out.entry(k.to_owned()).or_insert((b.file, n.range().0));
            }
        }
    }
    recycled(program, &mut out);
    super::pool_kills::add(program, bodies, locals, &mut out);
    out
}

/// Adds each kind held in a `recycle` pool, at the pool's declaration: a
/// spawn there can replace a member with no `kill` statement (03 ▸ Actor
/// references; 04 §3 ▸ Recycling pools). A `kill` found first keeps its
/// site.
fn recycled(program: &CheckedProgram<'_>, out: &mut Killable) {
    for (file, parse) in program.files.iter().enumerate() {
        for item in parse.file().items() {
            if item.kind != ldh_syntax::ast::ItemKind::Pool || !item.pool_recycles() {
                continue;
            }
            let Some(pool) = item.name().and_then(|n| program.symbols.pools.get(n.text)) else {
                continue;
            };
            let at = ldh_syntax::ast::Node::new(item.syntax(), item.source_text())
                .range()
                .0;
            out.entry(pool.kind.to_owned()).or_insert((file, at));
        }
    }
}

pub(crate) fn check(
    program: &CheckedProgram<'_>,
    body: &Body<'_>,
    local: &Local<'_>,
    ctx: &Context<'_, '_>,
    killable: &Killable,
) -> (Vec<ldh_diag::Diagnostic>, Vec<NodeKey>) {
    let mut w = Walk {
        s: Scope::new(program, body, killable),
        local,
        ctx,
        loop_waits: loop_waits(&body.stmts, local, ctx),
    };
    if body.kind == BodyKind::Task
        && let Some(c) = program.symbols.callables.get(body.name)
    {
        for p in &c.params {
            w.s.bind(p.name, &p.ty);
        }
    }
    if let Some((binder, kind)) = body.hit {
        let ty = w.s.named_ty(kind);
        w.s.bind(binder, &ty);
    }
    w.stmts(&body.stmts);
    (w.s.out, w.s.stale)
}

struct Walk<'c, 'a> {
    s: Scope<'c, 'a>,
    local: &'c Local<'a>,
    ctx: &'c Context<'c, 'a>,
    /// Each loop's last wait (loop_waits).
    loop_waits: HashMap<NodeId, Node<'a>>,
}

impl<'a> Walk<'_, 'a> {
    fn stmts(&mut self, stmts: &[Stmt<'a>]) {
        let depth = self.s.live.len();
        for s in stmts {
            self.stmt(*s);
        }
        // Bindings made in the block end with it; the held state of outer
        // ones carries on.
        self.s.live.truncate(depth);
    }

    fn block(&mut self, b: Block<'a>) {
        self.stmts(&b.stmts().collect::<Vec<_>>());
    }

    /// Each block from the same state; after them, a binding is held when
    /// any of them held it. `bind` is bound at the start of the first.
    fn branches(&mut self, blocks: &[Block<'a>], bind: Option<(&'a str, Ty)>) {
        let mut bind = bind;
        let each: Vec<_> = blocks
            .iter()
            .map(|b| (*b, bind.take().into_iter().collect()))
            .collect();
        self.bound_branches(&each);
    }

    /// As `branches`, each block with the bindings bound at its start (a
    /// chained condition's `let x = e` clauses).
    fn bound_branches(&mut self, blocks: &[(Block<'a>, Vec<(&'a str, Ty)>)]) {
        let start = self.s.held();
        let mut joined = start.clone();
        for (b, binds) in blocks {
            self.s.set_held(&start);
            let depth = self.s.live.len();
            for (name, ty) in binds {
                self.s.bind(name, ty);
            }
            self.block(*b);
            self.s.live.truncate(depth);
            for (j, h) in joined.iter_mut().zip(self.s.held()) {
                if j.is_none() {
                    *j = h;
                }
            }
        }
        self.s.set_held(&joined);
    }

    fn stmt(&mut self, s: Stmt<'a>) {
        let n = s.syntax();
        let blocks: Vec<Block<'a>> = s.blocks().collect();
        // `wait until c` evaluates c across the wait; `wait N` reads N once,
        // on entry (04 §3).
        let until = s.kind() == StmtKind::Wait && n.tokens().any(|t| t.text(n.source) == "until");
        if until {
            self.s.held_across(n);
        }
        // A `while` condition is evaluated again after each iteration, so
        // after the body's waits.
        if s.kind() == StmtKind::While {
            self.loop_head(n);
        }
        match s {
            // `b.pos.x = await t()` writes its place after the wait.
            Stmt::Assign(_) if self.waits(n) => {
                for c in n.children().filter(|c| c.kind() != NodeKind::Place) {
                    self.s.uses(c);
                }
                self.s.held_across(n);
                if let Some(p) = n.child(NodeKind::Place) {
                    self.s.uses(p);
                }
            }
            _ => self.s.uses(n),
        }
        match s {
            Stmt::If(i) => {
                let each: Vec<_> = i
                    .if_branches()
                    .into_iter()
                    .map(|b| (b.block, self.clause_binds(&b.clauses)))
                    .collect();
                self.bound_branches(&each);
            }
            Stmt::IfLet(i) => {
                let bind = i
                    .pattern()
                    .zip(i.value())
                    .and_then(|(p, v)| Some((binder(p)?, unwrap(self.ty(v.syntax())))));
                let then: Vec<Block<'a>> = i.then_block().into_iter().collect();
                let rest: Vec<Block<'a>> = i.else_block().into_iter().collect();
                // The binder is in scope in the first block only.
                let blocks: Vec<Block<'a>> = then.into_iter().chain(rest).collect();
                self.branches(&blocks, bind);
            }
            Stmt::Match(m) => {
                let arms: Vec<Block<'a>> = m.arms().filter_map(|a| a.block()).collect();
                self.branches(&arms, None);
            }
            Stmt::For(f) => {
                let bind = f.pattern().and_then(binder).map(|name| {
                    (
                        name,
                        f.iterable().map_or(Ty::Unknown, |e| self.elem(e.syntax())),
                    )
                });
                // The binder is fresh each iteration, so it is bound after
                // the loop head's state.
                self.loop_head(n);
                let depth = self.s.live.len();
                if let Some((name, ty)) = &bind {
                    self.s.bind(name, ty);
                }
                for b in &blocks {
                    self.block(*b);
                }
                self.s.live.truncate(depth);
            }
            _ => match s.kind() {
                StmtKind::Race | StmtKind::Par => {
                    let mut branches = blocks;
                    let finally = n.tokens().any(|t| t.text(n.source) == "finally");
                    let last = if finally { branches.pop() } else { None };
                    self.branches(&branches, None);
                    if let Some(f) = last {
                        self.block(f);
                    }
                }
                StmtKind::Loop | StmtKind::While | StmtKind::Repeat => {
                    // A `while`'s head was taken before its condition.
                    if s.kind() != StmtKind::While {
                        self.loop_head(n);
                    }
                    for b in &blocks {
                        self.block(*b);
                    }
                }
                StmtKind::Wait => {
                    if !until {
                        self.s.held_across(n);
                    }
                }
                StmtKind::Cut => {
                    for b in &blocks {
                        self.block(*b);
                    }
                    self.s.held_across(n);
                }
                _ => {
                    // The value is awaited before any block (a `let`'s
                    // `else`) runs.
                    if self.waits(n) {
                        self.s.held_across(n);
                    }
                    for b in &blocks {
                        self.block(*b);
                    }
                }
            },
        }
        self.binds(s);
    }

    /// A loop's body is walked once, so a use early in it must see a wait
    /// late in it, as the second iteration would: at the head, every
    /// binding in scope is held across the body's last wait.
    fn loop_head(&mut self, n: Node<'a>) {
        if let Some(w) = self.loop_waits.get(&id(n)) {
            self.s.held_across(*w);
        }
    }

    /// The bindings of a condition's `let x = e` clauses, each the value of
    /// its optional. `let b` binds nothing new.
    fn clause_binds(&self, clauses: &[Clause<'a>]) -> Vec<(&'a str, Ty)> {
        let bind = |l: &LetClause<'a>| {
            let name = binder(l.pattern()?)?;
            Some((name, unwrap(self.ty(l.value()?.syntax()))))
        };
        clauses
            .iter()
            .filter_map(|c| match c {
                Clause::Bind(l) => bind(l),
                _ => None,
            })
            .collect()
    }

    /// The binding a `let` or `var` makes, or the bindings of a guard,
    /// which last to the end of its block.
    fn binds(&mut self, s: Stmt<'a>) {
        if let Stmt::Guard(g) = s {
            for (name, ty) in self.clause_binds(&g.clauses()) {
                self.s.bind(name, &ty);
            }
            return;
        }
        let (name, v, unwrapped) = match s {
            Stmt::Let(l) => {
                let Some(name) = l.pattern().and_then(binder) else {
                    return;
                };
                (name, l.value(), l.else_block().is_some())
            }
            Stmt::Var(v) => {
                let Some(name) = v.name() else { return };
                (name.text, v.value(), false)
            }
            _ => return,
        };
        let ty = v.map_or(Ty::Unknown, |v| self.ty(v.syntax()));
        let ty = if unwrapped { unwrap(ty) } else { ty };
        self.s.bind(name, &ty);
    }

    fn ty(&self, n: Node<'a>) -> Ty {
        self.s
            .program
            .expr_types
            .get(&NodeKey::of(self.s.body.file, n))
            .cloned()
            .unwrap_or(Ty::Unknown)
    }

    /// The element type of an iterable: a pool's kind, or an array's or a
    /// ring's element.
    fn elem(&self, n: Node<'a>) -> Ty {
        let pools = &self.s.program.symbols.pools;
        if n.kind() == NodeKind::NameRef
            && let Some(pool) = n.words().next().and_then(|w| pools.get(w.text))
        {
            return Ty::Kind(pool.kind.to_owned());
        }
        match self.ty(n) {
            Ty::Array(t, _) | Ty::Ring(t, _) => *t,
            _ => Ty::Unknown,
        }
    }

    /// Whether statement `n`, outside its blocks, waits: it is a primitive
    /// wait, or it awaits a callable that can wait.
    fn waits(&self, n: Node<'a>) -> bool {
        std::iter::once(n)
            .chain(super::walk::outside_blocks(n))
            .any(|d| match d.kind() {
                NodeKind::WaitExpr => self.ctx.await_waits(self.local, d) != Waits::Never,
                _ => self.local.primitive_wait(d),
            })
    }
}

/// A pattern's single binder: `b` in `let b = …`.
fn binder(p: Pattern<'_>) -> Option<&str> {
    match p.shape() {
        PatternShape::Path { path, subs: None } => match path.as_slice() {
            [name] => Some(name.text),
            _ => None,
        },
        _ => None,
    }
}

/// The value type an optional narrows to.
fn unwrap(ty: Ty) -> Ty {
    match ty {
        Ty::Optional(inner) => *inner,
        t => t,
    }
}

/// Each loop's last wait statement in source order, from one walk over the
/// body: a wait, `yield` or `cut`, or a statement awaiting something that
/// can wait (calls.rs ▸ await_waits). Linear in the body, where walking
/// each loop's body twice would cost 2^depth for nested loops.
fn loop_waits<'a>(
    stmts: &[Stmt<'a>],
    local: &Local<'a>,
    ctx: &Context<'_, '_>,
) -> HashMap<NodeId, Node<'a>> {
    /// A statement the walk is inside, and the last wait seen in it.
    struct Open<'a> {
        depth: usize,
        node: Node<'a>,
        last: Option<Node<'a>>,
    }
    let mut out = HashMap::new();
    // A closed statement's last wait is the latest its parent has seen.
    let close = |o: Open<'a>, open: &mut Vec<Open<'a>>, out: &mut HashMap<_, _>| {
        let last = if o.node.kind() == NodeKind::CutStmt {
            Some(o.node)
        } else {
            o.last
        };
        let Some(w) = last else { return };
        if matches!(
            StmtKind::of(o.node.kind()),
            Some(StmtKind::Loop | StmtKind::While | StmtKind::Repeat | StmtKind::For)
        ) {
            out.insert(id(o.node), w);
        }
        if let Some(p) = open.last_mut() {
            p.last = Some(w);
        }
    };
    for s in stmts {
        let mut open: Vec<Open<'a>> = Vec::new();
        for (d, depth) in preorder_depth(s.syntax()) {
            while open.last().is_some_and(|o| o.depth >= depth) {
                let o = open.pop().expect("an open statement");
                close(o, &mut open, &mut out);
            }
            let wait = match d.kind() {
                NodeKind::WaitExpr if ctx.await_waits(local, d) != Waits::Never => {
                    open.last().map(|o| o.node)
                }
                NodeKind::WaitStmt | NodeKind::YieldStmt | NodeKind::TextStmt
                    if local.primitive_wait(d) =>
                {
                    Some(d)
                }
                _ => None,
            };
            if StmtKind::of(d.kind()).is_some() {
                open.push(Open {
                    depth,
                    node: d,
                    last: None,
                });
            }
            if let (Some(w), Some(o)) = (wait, open.last_mut()) {
                o.last = Some(w);
            }
        }
        while let Some(o) = open.pop() {
            close(o, &mut open, &mut out);
        }
    }
    out
}
