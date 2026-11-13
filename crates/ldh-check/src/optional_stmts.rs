//! D-OPTIONAL-UNCHECKED's walk of each statement (optional_flow.rs has
//! the rule and its state): how each one narrows, joins the paths through
//! it, or ends a narrowing.

use ldh_syntax::NodeKind;
use ldh_syntax::ast::{
    Arg, AssignStmt, BinExpr, BinOp, Expr, IfExpr, LetStmt, Name, VarStmt, exprs_of,
};

use super::never::Form;
use super::{Decl, Flow, Key, Narrowed, State, Walk, join};
use crate::implicit::single_binder;
use crate::kill_self::kills_self;
use crate::optional_conds::chain;
use crate::optional_judge::{of_kill, spawn_reason};
use crate::program::{NodeKey, Resolution};
use crate::ty::Ty;
use ldh_syntax::ast::Node;

/// Whether `e` is the literal `true`, parenthesized or not.
fn is_true(e: Expr<'_>) -> bool {
    match e {
        Expr::Paren(p) => p.inner().is_some_and(is_true),
        Expr::Literal(l) => l.text() == "true",
        _ => false,
    }
}

impl<'a> Walk<'_, 'a> {
    /// `if c { a } else { b }` as an expression: `a` is narrowed by what
    /// `c` rules out true, `b` by what it rules out false.
    #[inline(never)]
    pub(super) fn if_expr(&mut self, e: IfExpr<'a>, narrowed: &Narrowed<'a>) {
        let Some(cond) = e.cond() else {
            return self.children(e.0, narrowed);
        };
        let then = e.then_value().map(|t| t.syntax().range());
        let range = cond.syntax().range();
        for c in exprs_of(e.0) {
            let r = c.syntax().range();
            let keys = if r == range {
                Vec::new()
            } else if Some(r) == then {
                self.tested(cond, true)
            } else {
                self.tested(cond, false)
            };
            let inner = self.with(narrowed, &keys);
            self.node(c.syntax(), &inner);
        }
    }

    /// `a && b`, `a || b`: `b` runs only where `a` did not decide, so it
    /// is narrowed by what `a` rules out true (`&&`) or false (`||`). A
    /// chain of one operator is walked as a list, each operand narrowed by
    /// those before it, so a long chain costs neither stack nor a scan per
    /// operand (tests/it/depth.rs).
    #[inline(never)]
    pub(super) fn operands(&mut self, b: BinExpr<'a>, narrowed: &Narrowed<'a>) {
        let op = if b.op() == Some(BinOp::And) {
            BinOp::And
        } else {
            BinOp::Or
        };
        let mut inner = narrowed.to_vec();
        let mut before: Option<Expr<'a>> = None;
        for o in chain(Expr::Binary(b), op) {
            if let Some(p) = before {
                let keys = self.tested(p, op == BinOp::And);
                inner.extend(keys.into_iter().map(|k| (k, self.waits)));
            }
            self.node(o.syntax(), &inner);
            before = Some(o);
        }
    }

    /// A loop: its top drops what the body can end (optional_loops.rs); a
    /// `while`'s condition narrows the body, and its falsehood what
    /// follows; a `loop` leaves only by `break`.
    pub(super) fn looped(&mut self, n: Node<'a>, narrowed: &Narrowed<'a>) {
        let kind = n.kind();
        let is_while = kind == NodeKind::WhileStmt;
        if is_while {
            self.loop_top(n);
        }
        self.breaks.push(Vec::new());
        let mut exit: State<'a> = None;
        let mut cond_seen = false;
        for c in n.children() {
            if c.kind() == NodeKind::Block {
                if !is_while {
                    self.loop_top(n);
                    if kind != NodeKind::LoopStmt {
                        exit = self.state.clone();
                    }
                }
                // A `for`'s binders are the body's.
                self.visible.open(false);
                if kind == NodeKind::ForStmt {
                    self.bind_pattern(ldh_syntax::ast::ForStmt(n).pattern());
                }
                self.node(c, &[]);
                self.visible.close();
            } else if let (true, false, Some(cond)) = (is_while, cond_seen, Expr::cast(c)) {
                cond_seen = true;
                self.node(c, narrowed);
                let after = self.state.take();
                self.state = after.clone();
                self.narrow(&self.tested(cond, false));
                // `while true` leaves only by a `break`, as `loop` does
                // (review rv26 F7).
                exit = self.state.take().filter(|_| !is_true(cond));
                self.state = after;
                self.narrow(&self.tested(cond, true));
            } else {
                self.node(c, narrowed);
            }
        }
        let breaks = self.breaks.pop().unwrap_or_default();
        self.state = breaks.into_iter().fold(exit, join);
    }

    /// The top of loop `n`: what a later iteration may enter without.
    pub(super) fn loop_top(&mut self, n: Node<'a>) {
        let Some(facts) = self.loops.get(&n.range().0) else {
            return;
        };
        let (wait, kills) = (facts.last_wait, facts.kills.clone());
        if let Some(w) = wait {
            self.waited(w);
        }
        self.touched.extend(kills.iter().copied());
        if let Some(f) = &mut self.state {
            let dead = |k: &Key<'a>| matches!(k, Key::Local(d) if kills.contains(d.name()));
            f.narrowed.retain(|k| !dead(k));
            f.ended.retain(|k, _| !dead(k));
        }
    }

    /// A wait statement ends every narrowing; `wait until c` then narrows
    /// by `c`, which is evaluated after waiting.
    pub(super) fn wait_stmt(&mut self, n: Node<'a>, narrowed: &Narrowed<'a>) {
        let until = n.tokens().any(|t| t.text(n.source) == "until");
        if until {
            self.waited(n);
        }
        self.children(n, narrowed);
        if !until {
            self.waited(n);
        }
        if until && let Some(cond) = exprs_of(n).next() {
            self.narrow(&self.tested(cond, true));
        }
    }

    /// `match s { … }`: each arm from the state before it; a binder (or
    /// `_`) arm after a `none =>` arm binds the reference and narrows `s`;
    /// after the match, the arms' ends meet, and the state before it too
    /// unless a binder or `_` arm catches everything.
    pub(super) fn match_stmt(&mut self, n: Node<'a>, narrowed: &Narrowed<'a>) {
        let mut subject = None;
        let mut subject_expr = None;
        // A union, an enum or a table's row is matched exhaustively, or the
        // checker says D-MATCH-NOT-EXHAUSTIVE (patterns.rs ▸ exhaustive),
        // which says all there is to say of it; a number may match no arm.
        let mut total = false;
        for (i, c) in n
            .children()
            .filter(|c| c.kind() != NodeKind::Arm)
            .enumerate()
        {
            if i == 0 {
                subject_expr = Expr::cast(c);
                subject = subject_expr.and_then(|e| self.key_of(e));
                let ty = self.program.expr_types.get(&NodeKey::of(self.file, c));
                total = matches!(ty, Some(Ty::Union(_) | Ty::Enum(_) | Ty::Row(..)));
            }
            self.node(c, narrowed);
        }
        let entry = self.state.take();
        let mut after: State<'a> = None;
        let mut seen_none = false;
        for arm in n.children().filter(|c| c.kind() == NodeKind::Arm) {
            self.state = entry.clone();
            let pattern = arm.child(NodeKind::Pattern);
            let text = pattern.map_or("", |p| p.text().trim());
            let binder = pattern
                .and_then(ldh_syntax::ast::Pattern::cast)
                .and_then(single_binder);
            if let (Some(p), Some(s), "none", false) = (pattern, subject_expr, text, seen_none) {
                self.judge_none_arm(p, s);
            }
            let catches = text == "_" || binder.is_some();
            total |= catches;
            // The arm's binders are its own locals.
            self.visible.open(false);
            self.bind_pattern(pattern.map(ldh_syntax::ast::Pattern));
            if catches && seen_none {
                let mut keys: Vec<Key<'a>> = subject.into_iter().collect();
                keys.extend(binder.map(|b| Key::Local(self.decl(b.text))));
                self.narrow(&keys);
            }
            seen_none |= text == "none";
            self.node(arm, &[]);
            self.visible.close();
            after = join(after, self.state.take());
        }
        self.state = if total { after } else { join(after, entry) };
    }

    /// `if let s = v { … } else { … }`: `s` is the reference; the block is
    /// narrowed by `v` too when `v` is a name.
    pub(super) fn if_let(&mut self, n: Node<'a>, narrowed: &Narrowed<'a>) {
        let mut subject = Vec::new();
        let mut cur: State<'a> = None;
        let mut exits: State<'a> = None;
        let mut first = true;
        let mut opened = false;
        for c in n.children() {
            if c.kind() != NodeKind::Block {
                // The value sits inside the `if let`'s `LetClause`.
                let value = ldh_syntax::ast::LetClause::cast(c)
                    .and_then(|l| l.value())
                    .or_else(|| Expr::cast(c));
                if let Some(e) = value {
                    subject.extend(self.key_of(e));
                }
                self.node(c, narrowed);
                if let Some(l) = ldh_syntax::ast::LetClause::cast(c) {
                    let binder = l.pattern().map_or("", |p| p.0.text().trim());
                    self.judge_value(c, value, Form::Bind(binder));
                    self.visible.open(false);
                    opened = true;
                    self.bind_pattern(l.pattern());
                }
                continue;
            }
            if first {
                cur = self.state.clone();
                self.narrow(&subject);
                first = false;
            } else {
                self.state = cur.take();
            }
            self.node(c, &[]);
            exits = join(exits, self.state.take());
        }
        if opened {
            self.visible.close();
        }
        // With no `else`, the failed test falls through.
        self.state = join(exits, cur);
    }

    /// `spawn K in pool else { … }`: the `else` runs only when the pool is
    /// full, so the paths through it and past it meet.
    #[inline(never)]
    pub(super) fn spawn_stmt(&mut self, n: Node<'a>, narrowed: &Narrowed<'a>) {
        for c in n.children().filter(|c| c.kind() != NodeKind::Block) {
            self.node(c, narrowed);
        }
        let normal = self.state.clone();
        for b in n.children().filter(|c| c.kind() == NodeKind::Block) {
            self.node(b, &[]);
        }
        self.state = join(normal, self.state.take());
    }

    /// `let p = v` (or `let s = v else { … }`): the binder is narrowed
    /// when `v` is known to exist; after a `let … else`, `v` is too.
    pub(super) fn let_stmt(&mut self, n: Node<'a>, narrowed: &Narrowed<'a>) {
        let s = LetStmt(n);
        for c in n.children().filter(|c| c.kind() != NodeKind::Block) {
            self.node(c, narrowed);
        }
        let binder = s.pattern().and_then(single_binder);
        if let Some(b) = s.else_block() {
            let p = s.pattern().map_or("", |p| p.0.text().trim());
            self.judge_value(n, s.value(), Form::LetElse(p));
            let normal = self.state.clone();
            self.else_block(n, b.0);
            let otherwise = self.state.take();
            self.state = normal;
            if let Some(k) = s.value().and_then(|v| self.key_of(v)) {
                self.narrow(&[k]);
            }
            self.state = join(self.state.take(), otherwise);
        } else {
            self.bound(binder, s.value());
        }
    }

    pub(super) fn var_stmt(&mut self, n: Node<'a>, narrowed: &Narrowed<'a>) {
        self.children(n, narrowed);
        let s = VarStmt(n);
        self.bound(s.name(), s.value());
    }

    /// The local declared by `name` with value `v`: narrowed when `v` is
    /// known to exist (rulings ▸ Forty-eighth round 23); the reason it may
    /// be none, where a spawn bound it.
    pub(super) fn bound(&mut self, name: Option<Name<'a>>, v: Option<Expr<'a>>) {
        let Some(name) = name else { return };
        let decl = Decl::At(name.token.start, name.text);
        if self.exists(v) {
            self.narrow(&[Key::Local(decl)]);
        }
        if let Some(Expr::Spawn(s)) = v {
            let reason = spawn_reason(self.program, s);
            self.reasons.insert(decl, reason);
        }
    }

    /// `b = v`: the value first (it may wait), then the place; `b` is
    /// narrowed from here when `v` is known to exist, else it may be none.
    pub(super) fn assign(&mut self, n: Node<'a>, narrowed: &Narrowed<'a>) {
        for c in n.children().filter(|c| c.kind() != NodeKind::Place) {
            self.node(c, narrowed);
        }
        let a = AssignStmt(n);
        let Some(p) = a.place() else { return };
        self.node(p.0, narrowed);
        let key = NodeKey::of(self.file, p.0);
        if !p.segments().is_empty()
            || !matches!(
                self.program.resolutions.get(&key),
                Some(Resolution::Local | Resolution::Param)
            )
        {
            return;
        }
        let Some(base) = p.base() else { return };
        let k = Key::Local(self.decl(base.text));
        if self.exists(a.value()) {
            self.narrow(&[k]);
        } else {
            self.kill(k);
        }
    }

    /// `&b`: `b` may be none from here. `&b.vx` lends a field, which
    /// cannot make `b` none.
    #[inline(never)]
    pub(super) fn lent(&mut self, n: Node<'a>) {
        let a = Arg(n);
        if a.is_ref()
            && let Some(p) = a.place()
            && p.segments().is_empty()
            && let Some(b) = p.base()
        {
            let k = Key::Local(self.decl(b.text));
            self.kill(k);
        }
    }

    /// `return`, `break`, `continue`, `goto`, and a trail's own `kill self`
    /// or bare `kill` (04 §3: the trail stops there; question 281): no
    /// path goes on; a `break`'s state reaches the end of its loop, after any
    /// `finally` it leaves through (optional_finally.rs). A
    /// `kill` of another actor goes on.
    pub(super) fn leaves(&mut self, n: Node<'a>, narrowed: &Narrowed<'a>) {
        self.children(n, narrowed);
        if n.kind() == NodeKind::KillStmt && !kills_self(n) {
            return;
        }
        self.way_out(n);
        let state = self.state.take();
        if n.kind() == NodeKind::BreakStmt {
            self.break_state(state);
        }
    }

    /// `kill e`: an optional `e` is judged as an access is (rulings ▸
    /// Seventy-third round 6), unless a link inside it already drew this
    /// code (a place reports only its first unchecked link); a `kill self`
    /// leaves.
    #[inline(never)]
    pub(super) fn kill_stmt(&mut self, n: Node<'a>, narrowed: &Narrowed<'a>) {
        let before = self.out.len();
        self.leaves(n, narrowed);
        if self.out.len() > before {
            return;
        }
        if let Some(target) = n.children().find_map(Expr::cast) {
            self.kill_values(target, narrowed);
        }
    }

    /// The values `kill e` may kill, each judged as an access: an `if`'s
    /// values, each narrowed by its condition as the walk narrows them
    /// (`kill if c != none { c } else { d }` kills no none), and a `??`'s
    /// default, which is none only where the whole is; any other value
    /// itself (review rv64b F2: a call, a `??` and an `if` were accepted).
    /// By a loop, not recursion: nested `if`s cost no stack.
    #[inline(never)]
    fn kill_values(&mut self, e: Expr<'a>, narrowed: &Narrowed<'a>) {
        let mut todo = vec![(e, narrowed.to_vec())];
        while let Some((e, narrowed)) = todo.pop() {
            match crate::operand_ifs::unparen(e) {
                Expr::If(i) => {
                    let Some(cond) = i.cond() else { continue };
                    if let Some(v) = i.else_value() {
                        todo.push((v, self.with(&narrowed, &self.tested(cond, false))));
                    }
                    if let Some(v) = i.then_value() {
                        todo.push((v, self.with(&narrowed, &self.tested(cond, true))));
                    }
                }
                Expr::Coalesce(c) => {
                    if let Some(d) = c.rhs() {
                        todo.push((d, narrowed));
                    }
                }
                e => {
                    if let Some(a) = of_kill(self.program, self.file, e) {
                        self.judge(a, &narrowed);
                    }
                }
            }
        }
    }

    /// A handler: its own walk from nothing narrowed, its body narrowed by
    /// its `when`; the owner's state is untouched.
    pub(super) fn handler(&mut self, n: Node<'a>) {
        let owner = self.state.replace(Flow::default());
        for c in n.children() {
            self.node(c, &[]);
            if let Some(cond) = Expr::cast(c) {
                self.narrow(&self.tested(cond, true));
            }
        }
        self.state = owner;
    }

    /// `race` and `par`: each branch from the state before; after them the
    /// branches' ends meet, then `finally` runs, from every way out of the
    /// statement (optional_finally.rs).
    pub(super) fn branches(&mut self, n: Node<'a>, narrowed: &Narrowed<'a>) {
        let finally = n.tokens().any(|t| t.text(n.source) == "finally");
        let blocks: Vec<Node<'a>> = n
            .children()
            .filter(|c| c.kind() == NodeKind::Block)
            .collect();
        for c in n.children().filter(|c| c.kind() != NodeKind::Block) {
            self.node(c, narrowed);
        }
        let last = if finally {
            blocks.last().copied()
        } else {
            None
        };
        let is_last = |b: &Node<'a>| last.is_some_and(|l| l.range() == b.range());
        if last.is_some() {
            self.open_finally();
        }
        let entry = self.state.take();
        let mut after: State<'a> = None;
        // A par ends when every branch has, so a branch that always leaves
        // leaves it (a race ends with whichever branch ends first).
        let mut left = false;
        for b in blocks.iter().filter(|b| !is_last(b)) {
            self.state = entry.clone();
            self.node(*b, &[]);
            left |= self.state.is_none();
            after = join(after, self.state.take());
        }
        let par = n.kind() == NodeKind::ParStmt;
        self.state = after.filter(|_| !(par && left));
        if let Some(f) = last {
            self.finally_block(f);
        }
    }
}
