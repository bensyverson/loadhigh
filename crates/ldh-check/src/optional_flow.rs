//! D-OPTIONAL-UNCHECKED (03 ▸ Optional references): a field read or
//! written through a `Kind?` (or `Protocol?`) that is not narrowed.
//!
//! Judged, as built: an access `b.f` (read, or written through a place)
//! whose base is a local or parameter of an optional actor reference type,
//! as the walk typed it; `b.alive` is not a field read. 03's narrowing
//! forms: `let s = … else { }`, `if let s = … { }` and `match` bind a name
//! the walk already types as the reference itself; `if b != none { … }`
//! (or `none != b`, or such a test as one operand of an `&&` chain) narrows
//! `b` in its own block, its condition's other operands included, and not
//! in an `else` or after the `if`.
//!
//! Read as checked, the silent side, because 03 does not state them
//! (question 223): every later access to a name once it is tested in any
//! other way (`if b == none { return }`, a `while`, `wait until`, a
//! handler's `when`, `||`), once it is the value of `if let`, `let … else`
//! or `match` or a `match` arm's binder, once it is assigned whole or
//! passed as `&b`, and after an `if b != none` that has an `else`. A
//! condition tests a name it mentions other than as the base of a field
//! read: `b.vx > 0` reads a field through `b` and is judged like any other
//! read (review rv21 F1), while `b.alive`, `f(b)` and `b == c` test `b`.
//! Narrowing is not ended by a wait, which 03 says it should be ("not
//! across a wait"; question 223), and a field, a `var` or a single kind's
//! bare name is not judged.
//!
//! What is read as checked, and why a local may be none, belong to its
//! declaration, not its name (review rv21 F3, F4): two locals of one name
//! stand only in sibling scopes, and the one a name means is found as
//! literal_scan.rs finds it ([`Visible`]). A name no `let` or `var` of one
//! name declares (a parameter, a binder) is keyed by its text.
//!
//! One walk over each item's tree, in source order.

use std::collections::{HashMap, HashSet};

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::NodeKind;
use ldh_syntax::ast::{
    Arg, AssignStmt, BinOp, Expr, FieldExpr, IfExpr, Item, LetStmt, LitKind, MatchStmt, Name, Node,
    Place, PlaceSeg, SpawnExpr, VarStmt, exprs_of,
};

use crate::implicit::single_binder;
use crate::literal_scan::{Visible, declared};
use crate::program::{CheckedProgram, NodeKey, Resolution};
use crate::tile_handles::label;
use crate::ty::Ty;

/// The local a name means: the `let` or `var` declaring it, by the offset
/// of its declaring name, or, for a name no such local holds (a parameter,
/// a binder), the name itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Decl<'a> {
    At(usize),
    Name(&'a str),
}

struct Walk<'p, 'a> {
    program: &'p CheckedProgram<'a>,
    file: usize,
    item: Item<'a>,
    /// Locals read as checked from here to the end of the item.
    silenced: HashSet<Decl<'a>>,
    /// Why a local may be none, where a spawn bound it.
    reasons: HashMap<Decl<'a>, String>,
    /// The locals visible at this point of the walk.
    visible: Visible<'a>,
    out: Vec<Diagnostic>,
    depth: usize,
}

/// The names `e` tests: each it mentions, except as the base of a field
/// read (`b.vx`); `b.alive` tests `b`. Iterative, as deep as `e` goes.
fn tested<'a>(e: Node<'a>) -> Vec<&'a str> {
    let mut out = Vec::new();
    let mut stack = vec![e];
    while let Some(n) = stack.pop() {
        match n.kind() {
            NodeKind::FieldExpr => {
                let f = FieldExpr(n);
                let read = matches!(f.base(), Some(Expr::Name(_)))
                    && f.name().is_some_and(|w| w.text != "alive");
                if !read {
                    stack.extend(n.children());
                }
            }
            NodeKind::NameRef => out.extend(n.words().next().map(|w| w.text)),
            NodeKind::Place => {
                out.extend(n.words().next().map(|w| w.text));
                stack.extend(n.children());
            }
            _ => stack.extend(n.children()),
        }
    }
    out
}

fn is_none(e: Option<Expr<'_>>) -> bool {
    matches!(e, Some(Expr::Literal(l)) if l.kind() == LitKind::None)
}

/// The names `cond` tests with `!= none`, alone or as operands of `&&`.
fn narrowed_by<'a>(cond: Expr<'a>, out: &mut Vec<&'a str>) {
    match cond {
        Expr::Paren(p) => {
            if let Some(i) = p.inner() {
                narrowed_by(i, out);
            }
        }
        Expr::Binary(b) => {
            let (l, r) = (b.lhs(), b.rhs());
            match b.op() {
                Some(BinOp::And) => {
                    l.into_iter().chain(r).for_each(|e| narrowed_by(e, out));
                }
                Some(BinOp::Ne) => {
                    let name = match (l, r) {
                        (Some(Expr::Name(n)), r) if is_none(r) => n.name(),
                        (l, Some(Expr::Name(n))) if is_none(l) => n.name(),
                        _ => None,
                    };
                    out.extend(name.map(|n| n.text));
                }
                _ => {}
            }
        }
        _ => {}
    }
}

/// How deep the walk follows the tree. Past the checker's own guard
/// (expr.rs ▸ MAX_EXPR_DEPTH, 256 expressions, each two or more nodes deep)
/// nothing is typed, so nothing there can be judged, and the walk's frames
/// stay within the test thread's stack (tests/it/depth.rs).
const MAX_NODE_DEPTH: usize = 640;

impl<'a> Walk<'_, 'a> {
    fn node(&mut self, n: Node<'a>, narrowed: &[&'a str]) {
        if self.depth >= MAX_NODE_DEPTH {
            return;
        }
        self.depth += 1;
        self.enter(n);
        self.visit(n, narrowed);
        self.leave(n);
        self.depth -= 1;
    }

    /// Opens the scope `n` opens, as literal_scan.rs ▸ scan does: a block
    /// or a match arm, or a handler, which sees none of its owner's locals.
    #[inline(never)]
    fn enter(&mut self, n: Node<'a>) {
        match n.kind() {
            NodeKind::Block | NodeKind::Arm => self.visible.open(false),
            NodeKind::Handler => self.visible.open(true),
            _ => {}
        }
    }

    /// Closes the scope `n` opened, or declares the local `n` declares.
    #[inline(never)]
    fn leave(&mut self, n: Node<'a>) {
        match n.kind() {
            NodeKind::Block | NodeKind::Arm | NodeKind::Handler => self.visible.close(),
            _ => {
                if let Some(name) = declared(n) {
                    self.visible.declare(name.text, name.token.start);
                }
            }
        }
    }

    /// The local `name` means here.
    fn decl(&self, name: &'a str) -> Decl<'a> {
        self.visible
            .resolve(name)
            .map_or(Decl::Name(name), Decl::At)
    }

    /// Reads the locals `names` mean here as checked.
    fn silence(&mut self, names: impl IntoIterator<Item = &'a str>) {
        for name in names {
            let d = self.decl(name);
            self.silenced.insert(d);
        }
    }

    #[inline(never)]
    fn visit(&mut self, n: Node<'a>, narrowed: &[&'a str]) {
        match n.kind() {
            NodeKind::IfStmt => self.if_stmt(n, narrowed),
            NodeKind::IfExpr => self.if_expr(IfExpr(n), narrowed),
            NodeKind::WhileStmt
            | NodeKind::WaitStmt
            | NodeKind::Trigger
            | NodeKind::LetClause
            | NodeKind::MatchStmt => {
                self.tests_and_binders(n);
                self.children(n, narrowed);
            }
            NodeKind::LetStmt => {
                self.let_else_value(n);
                self.children(n, narrowed);
                let s = LetStmt(n);
                self.bound(s.pattern().and_then(single_binder), s.value());
            }
            NodeKind::VarStmt => {
                let s = VarStmt(n);
                self.children(n, narrowed);
                self.bound(s.name(), s.value());
            }
            NodeKind::Assign => {
                self.children(n, narrowed);
                self.assigned_whole(n);
            }
            NodeKind::Arg => {
                self.lent(n);
                self.children(n, narrowed);
            }
            NodeKind::FieldExpr => {
                let f = FieldExpr(n);
                if let Some(Expr::Name(base)) = f.base()
                    && let (Some(name), Some(field)) = (base.name(), f.name())
                {
                    self.judge(base.0, name.text, field.text, narrowed);
                }
                self.children(n, narrowed);
            }
            NodeKind::Place => {
                let p = Place(n);
                if let (Some(base), Some(PlaceSeg::Field(f))) = (p.base(), p.segments().first()) {
                    self.judge(n, base.text, f.text, narrowed);
                }
                self.children(n, narrowed);
            }
            _ => self.children(n, narrowed),
        }
    }

    /// A `while`, a wait, a `when`, a condition's `let x = e` (an `if let`'s,
    /// a chain's, a guard's) or a `match`: a test or a
    /// binding of each name its condition, value or scrutinee tests, read
    /// as checked from here on. A match arm's binder is typed as the
    /// scrutinee is, though its arm may exclude none (`none => …`, then `k
    /// => …`); only the match's own arms bind, so a `let` in an arm's body
    /// is judged (review rv21 F2). The helpers here run out of line, so
    /// `visit`'s frame stays small (tests/it/depth.rs).
    #[inline(never)]
    fn tests_and_binders(&mut self, n: Node<'a>) {
        for e in exprs_of(n) {
            self.silence(tested(e.syntax()));
        }
        if let Some(m) = MatchStmt::cast(n) {
            for p in m.arms().filter_map(|a| a.pattern()) {
                let mut inner = vec![p.0.node];
                inner.extend(p.0.node.descendants());
                for i in inner {
                    self.silence(Node::new(i, n.source).words().map(|w| w.text));
                }
            }
        }
    }

    /// `let s = v else { }`: what `v` tests is read as checked.
    #[inline(never)]
    fn let_else_value(&mut self, n: Node<'a>) {
        let s = LetStmt(n);
        if s.else_block().is_some()
            && let Some(v) = s.value()
        {
            self.silence(tested(v.syntax()));
        }
    }

    /// `b = …`: `b` is read as checked.
    #[inline(never)]
    fn assigned_whole(&mut self, n: Node<'a>) {
        if let Some(p) = AssignStmt(n).place()
            && p.segments().is_empty()
            && let Some(b) = p.base()
        {
            self.silence([b.text]);
        }
    }

    /// `&b`: `b` is read as checked.
    #[inline(never)]
    fn lent(&mut self, n: Node<'a>) {
        let a = Arg(n);
        if a.is_ref()
            && let Some(b) = a.place().and_then(|p| p.base())
        {
            self.silence([b.text]);
        }
    }

    fn children(&mut self, n: Node<'a>, narrowed: &[&'a str]) {
        for c in n.children() {
            self.node(c, narrowed);
        }
    }

    /// Records why the local declared by `name` may be none, where a spawn
    /// bound it.
    fn bound(&mut self, name: Option<Name<'a>>, value: Option<Expr<'a>>) {
        let (Some(name), Some(Expr::Spawn(s))) = (name, value) else {
            return;
        };
        let reason = spawn_reason(self.program, s);
        self.reasons.insert(Decl::At(name.token.start), reason);
    }

    /// `if c1 { … } else if c2 { … } else { … }`: each branch's block
    /// narrows the names its own condition tests with `!= none`.
    fn if_stmt(&mut self, n: Node<'a>, narrowed: &[&'a str]) {
        let mut tested_ne: Vec<&'a str> = Vec::new();
        let mut branch: Vec<&'a str> = Vec::new();
        let mut blocks = 0;
        for c in n.children() {
            if let Some(cond) = Expr::cast(c) {
                // A chain's tests are `&&`: a later clause and the block see
                // what the earlier ones narrowed (rulings ▸ Forty-seventh
                // round 13). A branch's narrowing ends at its block.
                narrowed_by(cond, &mut branch);
                let others: Vec<&'a str> = tested(c)
                    .into_iter()
                    .filter(|m| !branch.contains(m))
                    .collect();
                self.silence(others);
                let inner: Vec<&'a str> = narrowed.iter().chain(&branch).copied().collect();
                self.node(c, &inner);
                tested_ne.extend(branch.iter().copied());
            } else if c.kind() == NodeKind::Block {
                blocks += 1;
                let inner: Vec<&'a str> = narrowed.iter().chain(&branch).copied().collect();
                self.node(c, &inner);
                branch.clear();
            } else {
                // A `let` clause sees the tests before it.
                let inner: Vec<&'a str> = narrowed.iter().chain(&branch).copied().collect();
                self.node(c, &inner);
            }
        }
        // An `else` that leaves would narrow what follows by flow, which
        // 03 does not state: read as checked.
        if blocks > 1 {
            self.silence(tested_ne);
        }
    }

    /// `if c { a } else { b }` as an expression: `a` is narrowed by `c`.
    fn if_expr(&mut self, e: IfExpr<'a>, narrowed: &[&'a str]) {
        let Some(cond) = e.cond() else {
            return self.children(e.0, narrowed);
        };
        let mut branch = Vec::new();
        narrowed_by(cond, &mut branch);
        let others: Vec<&'a str> = tested(cond.syntax())
            .into_iter()
            .filter(|m| !branch.contains(m))
            .collect();
        self.silence(others);
        let inner: Vec<&'a str> = narrowed.iter().chain(&branch).copied().collect();
        let then = e.then_value().map(|t| t.syntax().range());
        for c in exprs_of(e.0) {
            let narrows =
                c.syntax().range() == cond.syntax().range() || Some(c.syntax().range()) == then;
            self.node(c.syntax(), if narrows { &inner } else { narrowed });
        }
    }

    /// D-OPTIONAL-UNCHECKED at `field` read or written through `name`,
    /// whose type and resolution are keyed by `key`.
    fn judge(&mut self, key: Node<'a>, name: &'a str, field: &str, narrowed: &[&'a str]) {
        let decl = self.decl(name);
        if field == "alive" || narrowed.contains(&name) || self.silenced.contains(&decl) {
            return;
        }
        let k = NodeKey::of(self.file, key);
        if !matches!(
            self.program.resolutions.get(&k),
            Some(Resolution::Local | Resolution::Param)
        ) {
            return;
        }
        let Some(ty @ Ty::Optional(inner)) = self.program.expr_types.get(&k) else {
            return;
        };
        if !inner.is_actor_ref() {
            return;
        }
        let spawned = self.reasons.get(&decl).cloned();
        let reason = spawned
            .clone()
            .unwrap_or_else(|| format!("its type is {ty}"));
        let (start, _) = key.range();
        let end = start + name.len();
        let d = Diagnostic::from_catalog(
            Code::OptionalUnchecked,
            self.program.files[self.file].span(start, end),
            &[("name", name), ("reason", &reason)],
        )
        .expect("08's template, filled with its holes")
        .with_item(label(&self.item, start));
        let d = match spawned {
            Some(_) => d,
            None => d.with_remedy(unspawned_remedy(name)),
        };
        self.out.push(d);
    }
}

/// The remedy where no spawn bound `name` (a parameter, a declared
/// `Ball?`), whose `if let {name} = …` would shadow it (rulings ▸
/// Forty-seventh round 7): test it, or bind a name other than its own.
fn unspawned_remedy(name: &str) -> String {
    let new = if name == "s" { "t" } else { "s" };
    format!(
        "check it: if {name} != none {{ … }}, or bind a new name: if let {new} = {name} {{ … }}"
    )
}

/// "spawn in shots can fail", or "spawn of Ball can fail" for a kind with
/// no pool.
fn spawn_reason(program: &CheckedProgram<'_>, s: SpawnExpr<'_>) -> String {
    let kind = s.kind_name().map_or("", |k| k.text);
    let pool = s
        .pool()
        .map(|p| p.text)
        .or_else(|| program.symbols.kinds.get(kind).and_then(|k| k.pool));
    match pool {
        Some(p) => format!("spawn in {p} can fail"),
        None => format!("spawn of {kind} can fail"),
    }
}

/// D-OPTIONAL-UNCHECKED at each unchecked access through an optional
/// reference.
pub(crate) fn check(program: &CheckedProgram<'_>) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for (file, parse) in program.files.iter().enumerate() {
        for item in parse.file().items() {
            let mut walk = Walk {
                program,
                file,
                item,
                silenced: HashSet::new(),
                reasons: HashMap::new(),
                visible: Visible::default(),
                out: Vec::new(),
                depth: 0,
            };
            walk.visible.open(false);
            walk.node(Node::new(item.syntax(), item.source_text()), &[]);
            out.extend(walk.out);
        }
    }
    out
}
