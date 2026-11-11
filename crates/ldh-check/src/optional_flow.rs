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
//! or `match` or a `match` arm's binder, once it is assigned whole or passed as `&b`, and after an
//! `if b != none` that has an `else`. Narrowing is not ended by a wait,
//! which 03 says it should be ("not across a wait"; question 223), and a
//! field, a `var` or a single kind's bare name is not judged.
//!
//! One walk over each item's tree, in source order.

use std::collections::{HashMap, HashSet};

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::NodeKind;
use ldh_syntax::ast::{
    Arg, AssignStmt, BinOp, Expr, FieldExpr, IfExpr, Item, LetStmt, LitKind, Node, Place, PlaceSeg,
    SpawnExpr, VarStmt, exprs_of,
};

use crate::program::{CheckedProgram, NodeKey, Resolution};
use crate::tile_handles::label;
use crate::ty::Ty;

struct Walk<'p, 'a> {
    program: &'p CheckedProgram<'a>,
    file: usize,
    item: Item<'a>,
    /// Names read as checked from here to the end of the item.
    silenced: HashSet<&'a str>,
    /// Why a local may be none, where a spawn bound it.
    reasons: HashMap<&'a str, String>,
    out: Vec<Diagnostic>,
    depth: usize,
}

/// The names `e` mentions.
fn mentions<'a>(e: Node<'a>) -> Vec<&'a str> {
    let mut out = Vec::new();
    let mut nodes = vec![e.node];
    nodes.extend(e.node.descendants());
    for d in nodes {
        let n = Node::new(d, e.source);
        match n.kind() {
            NodeKind::NameRef => out.extend(n.words().next().map(|w| w.text)),
            NodeKind::Place => out.extend(n.words().next().map(|w| w.text)),
            _ => {}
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
        self.visit(n, narrowed);
        self.depth -= 1;
    }

    #[inline(never)]
    fn visit(&mut self, n: Node<'a>, narrowed: &[&'a str]) {
        match n.kind() {
            NodeKind::IfStmt => self.if_stmt(n, narrowed),
            NodeKind::IfExpr => self.if_expr(IfExpr(n), narrowed),
            NodeKind::WhileStmt
            | NodeKind::WaitStmt
            | NodeKind::Trigger
            | NodeKind::IfLet
            | NodeKind::MatchStmt => {
                // A test or a binding of each name the condition, value or
                // scrutinee mentions: read as checked from here on.
                for e in exprs_of(n) {
                    self.silenced.extend(mentions(e.syntax()));
                }
                // A match arm's binder is typed as the scrutinee is, though
                // its arm may exclude none (`none => …`, then `k => …`).
                if n.kind() == NodeKind::MatchStmt {
                    for d in n.node.descendants() {
                        if d.kind == NodeKind::Pattern {
                            let mut inner = vec![d];
                            inner.extend(d.descendants());
                            for i in inner {
                                self.silenced
                                    .extend(Node::new(i, n.source).words().map(|w| w.text));
                            }
                        }
                    }
                }
                self.children(n, narrowed);
            }
            NodeKind::LetStmt => {
                let s = LetStmt(n);
                if s.else_block().is_some()
                    && let Some(v) = s.value()
                {
                    self.silenced.extend(mentions(v.syntax()));
                }
                self.children(n, narrowed);
                let name = s.pattern().map(|p| p.0.text().trim());
                self.bound(name, s.value());
            }
            NodeKind::VarStmt => {
                let s = VarStmt(n);
                self.children(n, narrowed);
                self.bound(s.name().map(|n| n.text), s.value());
            }
            NodeKind::Assign => {
                let s = AssignStmt(n);
                self.children(n, narrowed);
                if let Some(p) = s.place()
                    && p.segments().is_empty()
                    && let Some(b) = p.base()
                {
                    self.silenced.insert(b.text);
                }
            }
            NodeKind::Arg => {
                let a = Arg(n);
                if a.is_ref()
                    && let Some(b) = a.place().and_then(|p| p.base())
                {
                    self.silenced.insert(b.text);
                }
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

    fn children(&mut self, n: Node<'a>, narrowed: &[&'a str]) {
        for c in n.children() {
            self.node(c, narrowed);
        }
    }

    /// Records why `name` may be none, where a spawn bound it.
    fn bound(&mut self, name: Option<&'a str>, value: Option<Expr<'a>>) {
        let (Some(name), Some(Expr::Spawn(s))) = (name, value) else {
            return;
        };
        let reason = spawn_reason(self.program, s);
        self.reasons.insert(name, reason);
    }

    /// `if c1 { … } else if c2 { … } else { … }`: each branch's block
    /// narrows the names its own condition tests with `!= none`.
    fn if_stmt(&mut self, n: Node<'a>, narrowed: &[&'a str]) {
        let mut tested: Vec<&'a str> = Vec::new();
        let mut branch: Vec<&'a str> = Vec::new();
        let mut blocks = 0;
        for c in n.children() {
            if let Some(cond) = Expr::cast(c) {
                branch.clear();
                narrowed_by(cond, &mut branch);
                let others: Vec<&'a str> = mentions(c)
                    .into_iter()
                    .filter(|m| !branch.contains(m))
                    .collect();
                self.silenced.extend(others);
                let inner: Vec<&'a str> = narrowed.iter().chain(&branch).copied().collect();
                self.node(c, &inner);
                tested.extend(branch.iter().copied());
            } else if c.kind() == NodeKind::Block {
                blocks += 1;
                let inner: Vec<&'a str> = narrowed.iter().chain(&branch).copied().collect();
                self.node(c, &inner);
                branch.clear();
            } else {
                self.node(c, narrowed);
            }
        }
        // An `else` that leaves would narrow what follows by flow, which
        // 03 does not state: read as checked.
        if blocks > 1 {
            self.silenced.extend(tested);
        }
    }

    /// `if c { a } else { b }` as an expression: `a` is narrowed by `c`.
    fn if_expr(&mut self, e: IfExpr<'a>, narrowed: &[&'a str]) {
        let Some(cond) = e.cond() else {
            return self.children(e.0, narrowed);
        };
        let mut branch = Vec::new();
        narrowed_by(cond, &mut branch);
        let others: Vec<&'a str> = mentions(cond.syntax())
            .into_iter()
            .filter(|m| !branch.contains(m))
            .collect();
        self.silenced.extend(others);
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
        if field == "alive" || narrowed.contains(&name) || self.silenced.contains(name) {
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
        let reason = self
            .reasons
            .get(name)
            .cloned()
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
        self.out.push(d);
    }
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
                out: Vec::new(),
                depth: 0,
            };
            walk.node(Node::new(item.syntax(), item.source_text()), &[]);
            out.extend(walk.out);
        }
    }
    out
}
