//! D-OPTIONAL-UNCHECKED's walk of each statement (optional_flow.rs has
//! the rule and its state): how each one joins the paths through it, or
//! ends a narrowing. No statement narrows but a `let b` clause
//! (optional_clauses.rs; rulings ▸ Seventy-sixth round 1).

use ldh_syntax::NodeKind;
use ldh_syntax::ast::{Arg, AssignStmt, Expr, LetStmt, Name, VarStmt};

use super::never::Form;
use super::{Decl, Flow, Key, State, Walk, join};
use crate::kill_self::kills_self;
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
    /// A loop: its top drops what the body can end (optional_loops.rs); a
    /// `while` leaves where its condition fails, and a `loop` (or `while
    /// true`) only by `break`.
    pub(super) fn looped(&mut self, n: Node<'a>) {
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
                self.node(c);
                self.visible.close();
                if matches!(kind, NodeKind::RepeatStmt | NodeKind::ForStmt)
                    && self.counted_exit(n, c)
                {
                    exit = None;
                }
            } else if let (true, false, Some(cond)) = (is_while, cond_seen, Expr::cast(c)) {
                cond_seen = true;
                self.node(c);
                // `while true` leaves only by a `break`, as `loop` does
                // (review rv26 F7).
                exit = self.state.clone().filter(|_| !is_true(cond));
            } else {
                self.node(c);
            }
        }
        let breaks = self.breaks.pop().unwrap_or_default();
        self.state = breaks.into_iter().fold(exit, join);
    }

    /// Whether `repeat` or `for` `n`, its body `body` just walked, leaves
    /// on every path: every pass leaves (by no `break` or `continue` of its
    /// own) and the loop surely runs one (no_return.rs ▸ runs_a_pass), so
    /// the path past it with no pass is no path. It ends its own path only,
    /// as a `return` does, for D-NO-RETURN and D-ELSE-MUST-LEAVE alike
    /// (question 983; review rv210 F1). Out of line, off the walk's frame.
    #[inline(never)]
    fn counted_exit(&mut self, n: Node<'a>, body: Node<'a>) -> bool {
        let broke = self.breaks.last().is_some_and(|b| !b.is_empty());
        self.state.is_none()
            && !broke
            && !crate::no_return::continues(body)
            && crate::no_return::runs_a_pass(self.program, self.consts, self.file, n)
    }

    /// The top of loop `n`: what a later iteration may enter without.
    pub(super) fn loop_top(&mut self, n: Node<'a>) {
        let Some(facts) = self.loops.get(&n.range().0) else {
            return;
        };
        let (wait, mut kills) = (facts.last_wait, facts.kills.clone());
        if let Some(w) = wait {
            self.waited(w);
        }
        // An unwrapped name is a `let`: its assignment is refused, and ends
        // nothing (rulings ▸ Seventy-eighth round 1).
        kills.retain(|n| !self.is_unwrapped_let(Key::Local(self.decl(n))));
        self.touched.extend(kills.iter().copied());
        if let Some(f) = &mut self.state {
            let dead = |k: &Key<'a>| matches!(k, Key::Local(d) if kills.contains(d.name()));
            f.narrowed.retain(|k| !dead(k));
            f.ended.retain(|k, _| !dead(k));
        }
    }

    /// A wait statement ends every narrowing; `wait until c` evaluates `c`
    /// after waiting.
    pub(super) fn wait_stmt(&mut self, n: Node<'a>) {
        let until = n.tokens().any(|t| t.text(n.source) == "until");
        if until {
            self.waited(n);
        }
        self.children(n);
        if !until {
            self.waited(n);
        }
    }

    /// `match s { … }`: each arm from the state before it; after the match,
    /// the arms' ends meet, and the state before it too unless the arms
    /// catch everything: an unguarded `_` or binder arm, or unguarded
    /// `true` and `false` arms of a bool (review rv210 F3). A guarded arm
    /// covers nothing, as D-MATCH-NOT-EXHAUSTIVE counts it. A binder arm
    /// binds the scrutinee as it is, an optional one may be none whatever
    /// arm came before (rulings ▸ Seventy-sixth round 1).
    pub(super) fn match_stmt(&mut self, n: Node<'a>) {
        let mut subject_expr = None;
        // A union, an enum or a table's row is matched exhaustively, or the
        // checker says D-MATCH-NOT-EXHAUSTIVE (match_rules.rs ▸ exhaustive),
        // which says all there is to say of it; a number may match no arm,
        // and a bool may too, which that rule does not judge.
        let mut total = false;
        let mut bool_arms = None;
        for (i, c) in n
            .children()
            .filter(|c| c.kind() != NodeKind::Arm)
            .enumerate()
        {
            if i == 0 {
                subject_expr = Expr::cast(c);
                let ty = self.program.expr_types.get(&NodeKey::of(self.file, c));
                total = matches!(ty, Some(Ty::Union(_) | Ty::Enum(_) | Ty::Row(..)));
                bool_arms = (ty == Some(&Ty::Bool)).then_some((false, false));
            }
            self.node(c);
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
                .and_then(crate::implicit::single_binder);
            if let (Some(p), Some(s), "none", false) = (pattern, subject_expr, text, seen_none) {
                self.judge_none_arm(p, s);
            }
            if !arm.has_word("if") {
                total |= text == "_" || binder.is_some();
                if let Some((t, f)) = &mut bool_arms {
                    *t |= text == "true";
                    *f |= text == "false";
                }
            }
            seen_none |= text == "none";
            // The arm's binders are its own locals.
            self.visible.open(false);
            self.bind_pattern(pattern.map(ldh_syntax::ast::Pattern));
            self.node(arm);
            self.visible.close();
            after = join(after, self.state.take());
        }
        total |= bool_arms == Some((true, true));
        self.state = if total { after } else { join(after, entry) };
    }

    /// `if let s = v { … } else { … }`: `s` is a plain reference, and `v`
    /// stays as it was.
    pub(super) fn if_let(&mut self, n: Node<'a>) {
        let mut cur: State<'a> = None;
        let mut exits: State<'a> = None;
        let mut first = true;
        let mut opened = false;
        for c in n.children() {
            if c.kind() != NodeKind::Block {
                self.node(c);
                if let Some(l) = ldh_syntax::ast::LetClause::cast(c) {
                    let binder = l.pattern().map_or("", |p| p.0.text().trim());
                    self.judge_value(c, l.value(), Form::Bind(binder));
                    self.visible.open(false);
                    opened = true;
                    self.bind_pattern(l.pattern());
                }
                continue;
            }
            if first {
                cur = self.state.clone();
                first = false;
            } else {
                self.state = cur.take();
            }
            self.node(c);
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
    pub(super) fn spawn_stmt(&mut self, n: Node<'a>) {
        for c in n.children().filter(|c| c.kind() != NodeKind::Block) {
            self.node(c);
        }
        let normal = self.state.clone();
        for b in n.children().filter(|c| c.kind() == NodeKind::Block) {
            self.node(b);
        }
        self.state = join(normal, self.state.take());
    }

    /// `let p = v` (or `let s = v else { … }`, whose `else` must leave).
    pub(super) fn let_stmt(&mut self, n: Node<'a>) {
        let s = LetStmt(n);
        for c in n.children().filter(|c| c.kind() != NodeKind::Block) {
            self.node(c);
        }
        if let Some(b) = s.else_block() {
            let p = s.pattern().map_or("", |p| p.0.text().trim());
            self.judge_value(n, s.value(), Form::LetElse(p));
            let normal = self.state.clone();
            self.else_block(n, b.0);
            let otherwise = self.state.take();
            self.state = join(normal, otherwise);
        } else {
            let binder = s.pattern().and_then(crate::implicit::single_binder);
            self.bound(binder, s.value(), n.child(NodeKind::Type).is_some());
        }
    }

    pub(super) fn var_stmt(&mut self, n: Node<'a>) {
        self.children(n);
        let s = VarStmt(n);
        self.bound(s.name(), s.value(), n.child(NodeKind::Type).is_some());
    }

    /// The local declared by `name` with value `v` (`typed`: with a written
    /// type): the reason it may be none, where a spawn bound it. With no
    /// written type it takes its value's type, and the value of a name
    /// `let b` unwrapped is a plain reference, as the elaborator types it
    /// (today's checker records the name's declared `Ball?` there), so the
    /// new local is unwrapped too. A written `Ball?` stays optional.
    pub(super) fn bound(&mut self, name: Option<Name<'a>>, v: Option<Expr<'a>>, typed: bool) {
        let Some(name) = name else { return };
        let decl = Decl::At(name.token.start, name.text);
        let unwrapped = v
            .map(crate::operand_ifs::unparen)
            .and_then(|v| self.key_of(v))
            .is_some_and(|k| matches!(k, Key::Local(_)) && self.is_narrowed(k));
        if !typed && unwrapped {
            self.narrow(Key::Local(decl));
            if let Some(v) = v {
                self.note_lasting(Key::Local(decl), v.syntax());
            }
        }
        if let Some(Expr::Spawn(s)) = v {
            let reason = spawn_reason(s);
            self.reasons.insert(decl, reason);
        }
    }

    /// `b = v`: the value first (it may wait), then the place; a whole
    /// local assigned ends its narrowing, whatever the value.
    pub(super) fn assign(&mut self, n: Node<'a>) {
        for c in n.children().filter(|c| c.kind() != NodeKind::Place) {
            self.node(c);
        }
        let a = AssignStmt(n);
        let Some(p) = a.place() else { return };
        self.node(p.0);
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
        if !self.is_unwrapped_let(k) {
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
            if !self.is_unwrapped_let(k) {
                self.kill(k);
            }
        }
    }

    /// `return`, `break`, `continue`, `goto`, and a trail's own `kill self`
    /// or bare `kill` (04 §3: the trail stops there; question 281): no
    /// path goes on; a `break`'s state reaches the end of its loop, after any
    /// `finally` it leaves through (optional_finally.rs). A
    /// `kill` of another actor goes on.
    pub(super) fn leaves(&mut self, n: Node<'a>) {
        self.children(n);
        if n.kind() == NodeKind::KillStmt && !kills_self(n) {
            return;
        }
        self.way_out(n);
        let state = self.state.take();
        self.returned |= n.kind() == NodeKind::ReturnStmt && state.is_some();
        if n.kind() == NodeKind::BreakStmt {
            self.break_state(state);
        }
    }

    /// `kill e`: an optional `e` is judged as an access is (rulings ▸
    /// Seventy-third round 6), unless a link inside it already drew this
    /// code (a place reports only its first unchecked link); a `kill self`
    /// leaves.
    #[inline(never)]
    pub(super) fn kill_stmt(&mut self, n: Node<'a>) {
        let before = self.out.len();
        self.leaves(n);
        if self.out.len() > before {
            return;
        }
        if let Some(target) = n.children().find_map(Expr::cast) {
            self.kill_values(target);
        }
    }

    /// The values `kill e` may kill, each judged as an access: an `if`'s
    /// values, and a `??`'s default, which is none only where the whole is;
    /// any other value itself (review rv64b F2: a call, a `??` and an `if`
    /// were accepted). By a loop, not recursion: nested `if`s cost no stack.
    #[inline(never)]
    fn kill_values(&mut self, e: Expr<'a>) {
        let mut todo = vec![e];
        while let Some(e) = todo.pop() {
            match crate::operand_ifs::unparen(e) {
                Expr::If(i) => {
                    todo.extend(i.else_value());
                    todo.extend(i.then_value());
                }
                Expr::Coalesce(c) => todo.extend(c.rhs()),
                e => {
                    if let Some(a) = of_kill(self.program, self.file, e) {
                        self.judge(a);
                    }
                }
            }
        }
    }

    /// A handler: its own walk from nothing narrowed; the owner's state is
    /// untouched.
    pub(super) fn handler(&mut self, n: Node<'a>) {
        let owner = self.state.replace(Flow::default());
        self.children(n);
        self.state = owner;
    }

    /// `race` and `par`: each branch from the state before; after them the
    /// branches' ends meet, then `finally` runs, from every way out of the
    /// statement (optional_finally.rs).
    pub(super) fn branches(&mut self, n: Node<'a>) {
        let finally = n.tokens().any(|t| t.text(n.source) == "finally");
        let blocks: Vec<Node<'a>> = n
            .children()
            .filter(|c| c.kind() == NodeKind::Block)
            .collect();
        for c in n.children().filter(|c| c.kind() != NodeKind::Block) {
            self.node(c);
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
            self.node(*b);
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
