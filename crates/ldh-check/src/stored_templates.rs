//! D-TEMPLATE-HOLE-NOT-ADDRESSABLE (03 ▸ Templates): a template stored in
//! a variable or passed to a task keeps references to its holes' sources,
//! never copied values, so a hole there may be a variable, a field, a
//! table or array cell or a constant, and a hole with a call or arithmetic
//! is refused. A template shown at once (`say`, `text … at`, a menu item)
//! may hold any expression.
//!
//! Stored, as built: a string literal with holes that is the whole value
//! of a local `let` or `var`, a top-level `var` or `let` (rulings ▸
//! Forty-third round 9: its holes are read where it is shown), a plain
//! assignment, an owner's field default, or an argument of a task. Passed
//! to a `fn` or `proc`, built into a record or an array, or returned, a
//! template is not judged, nor is one chosen by an `if`.
//!
//! Without an address, as built: arithmetic (`+`, `-`, `*`, `/`, `%`, the
//! saturating forms, a negation of anything but a literal) anywhere in the
//! hole, or a call of a `fn` or a built-in function. A hole with a call of
//! a proc or task, `rand` included, is left to D-PROC-IN-EXPRESSION and
//! D-TASK-WITHOUT-AWAIT, one diagnostic per cause, and so is one with a
//! qualified call, which this pass does not resolve. Casts, comparisons,
//! logic and bit operations are neither a call nor arithmetic in 03's
//! words, and are left alone (question 221).

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::NodeKind;
use ldh_syntax::ast::{
    AssignStmt, BinExpr, BinOp, Expr, FieldDecl, Hole, Item, ItemKind, LetStmt, Node, UnOp,
    UnaryExpr, VarStmt,
};

use crate::program::{CheckedProgram, NodeKey, Resolution};
use crate::symbols::Def;
use crate::tile_handles::{call_parts, label};

/// What a hole is, for this rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Verdict {
    Addressable,
    NoAddress,
    /// Another rule's (a proc or task call), or a call not resolved here.
    Left,
}

/// Where a template is stored, for the remedy: a local store can put a
/// `let` before it; a top-level `var` or `let` and a field default cannot
/// (rulings ▸ Forty-seventh round 6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Store {
    Local,
    Fixed,
}

/// The names hole `e` reads, each once, in order: not a call's callee.
fn names_read<'a>(e: Expr<'a>) -> Vec<&'a str> {
    let root = e.syntax();
    let mut nodes = vec![root.node];
    nodes.extend(root.node.descendants());
    let callees: Vec<_> = nodes
        .iter()
        .filter(|d| d.kind == NodeKind::CallExpr)
        .filter_map(|d| Node::new(d, root.source).children().next())
        .map(|c| c.range())
        .collect();
    let mut out: Vec<&'a str> = Vec::new();
    for d in nodes {
        let n = Node::new(d, root.source);
        if n.kind() == NodeKind::NameRef
            && !callees.contains(&n.range())
            && let Some(w) = n.words().next()
            && !out.contains(&w.text)
        {
            out.push(w.text);
        }
    }
    out
}

/// The remedy for a hole `e` of a template stored where no `let` can
/// stand before it.
fn fixed_remedy(e: Expr<'_>) -> String {
    let names = names_read(e);
    if names.is_empty() {
        return "keep the value in a var and name the var in the hole".to_owned();
    }
    format!(
        "keep the value in a var, update it where {} changes, and name the var in the hole",
        names.join(" or ")
    )
}

/// The string literal with holes that `e` is, through parentheses.
fn template(e: Expr<'_>) -> Option<ldh_syntax::ast::Literal<'_>> {
    match e {
        Expr::Paren(p) => p.inner().and_then(template),
        Expr::Literal(l) if l.holes().next().is_some() => Some(l),
        _ => None,
    }
}

struct Pass<'p, 'a> {
    program: &'p CheckedProgram<'a>,
    file: usize,
    out: Vec<Diagnostic>,
}

impl<'a> Pass<'_, 'a> {
    fn verdict(&self, hole: Expr<'a>) -> Verdict {
        let mut verdict = Verdict::Addressable;
        let root = hole.syntax();
        let mut nodes = vec![root.node];
        nodes.extend(root.node.descendants());
        for d in nodes {
            let n = Node::new(d, root.source);
            match n.kind() {
                NodeKind::BinExpr => {
                    let arith = matches!(
                        BinExpr(n).op(),
                        Some(
                            BinOp::Add
                                | BinOp::Sub
                                | BinOp::SatAdd
                                | BinOp::SatSub
                                | BinOp::WrapAdd
                                | BinOp::WrapSub
                                | BinOp::Mul
                                | BinOp::WrapMul
                                | BinOp::Div
                                | BinOp::Rem
                        )
                    );
                    if arith {
                        verdict = Verdict::NoAddress;
                    }
                }
                NodeKind::UnaryExpr => {
                    let u = UnaryExpr(n);
                    let literal = matches!(u.operand(), Some(Expr::Literal(_)));
                    if u.op() == Some(UnOp::Neg) && !literal {
                        verdict = Verdict::NoAddress;
                    }
                }
                NodeKind::CallExpr => {
                    let Some(callee) = n
                        .children()
                        .next()
                        .filter(|c| c.kind() == NodeKind::NameRef)
                    else {
                        return Verdict::Left;
                    };
                    let key = NodeKey::of(self.file, callee);
                    match self.program.resolutions.get(&key) {
                        Some(Resolution::Item(Def::Fn)) => verdict = Verdict::NoAddress,
                        Some(Resolution::Builtin) if callee.text().trim() != "rand" => {
                            verdict = Verdict::NoAddress;
                        }
                        Some(Resolution::Item(Def::Record | Def::Union | Def::Kind)) => {}
                        _ => return Verdict::Left,
                    }
                }
                _ => {}
            }
        }
        verdict
    }

    /// Judges each hole of `value`, when it is a template stored in `place`.
    fn stored(&mut self, item: &Item<'a>, place: &str, value: Option<Expr<'a>>, store: Store) {
        let Some(l) = value.and_then(template) else {
            return;
        };
        let holes: Vec<Hole<'a>> = l.holes().collect();
        for h in holes {
            let Some(e) = h.expr() else { continue };
            if self.verdict(e) != Verdict::NoAddress {
                continue;
            }
            let (start, end) = e.syntax().range();
            let text = e.syntax().text().trim();
            let d = Diagnostic::from_catalog(
                Code::TemplateHoleNotAddressable,
                self.program.files[self.file].span(start, end),
                &[("place", place), ("expr", text)],
            )
            .expect("08's template, filled with its holes")
            .with_item(label(item, start));
            let d = match store {
                Store::Local => d,
                Store::Fixed => d.with_remedy(fixed_remedy(e)),
            };
            self.out.push(d);
        }
    }

    /// The stores under `item`'s body: locals, assignments, field
    /// defaults and task arguments.
    fn body(&mut self, item: &Item<'a>) {
        let node = Node::new(item.syntax(), item.source_text());
        for d in node.node.descendants() {
            let n = Node::new(d, node.source);
            match n.kind() {
                NodeKind::LetStmt => {
                    let s = LetStmt(n);
                    let name = s.pattern().map(|p| p.0.text().trim());
                    if let Some(name) = name.filter(|t| is_name(t)) {
                        self.stored(item, name, s.value(), Store::Local);
                    }
                }
                NodeKind::VarStmt => {
                    let s = VarStmt(n);
                    if let Some(name) = s.name() {
                        self.stored(item, name.text, s.value(), Store::Local);
                    }
                }
                NodeKind::Assign => {
                    let s = AssignStmt(n);
                    if !s.is_compound()
                        && let Some(p) = s.place()
                    {
                        self.stored(item, p.0.text().trim(), s.value(), Store::Local);
                    }
                }
                NodeKind::Field => {
                    let f = FieldDecl(n);
                    if let Some(name) = f.name() {
                        self.stored(item, name.text, f.default(), Store::Fixed);
                    }
                }
                _ => self.task_args(item, n),
            }
        }
    }

    /// A template passed to a task is stored in its parameter.
    fn task_args(&mut self, item: &Item<'a>, n: Node<'a>) {
        let Some((callee, args)) = call_parts(n) else {
            return;
        };
        let key = NodeKey::of(self.file, callee);
        if self.program.resolutions.get(&key) != Some(&Resolution::Item(Def::Task)) {
            return;
        }
        let Some(task) = callee.words().next().map(|w| w.text) else {
            return;
        };
        let Some(sig) = self.program.symbols.callables.get(task) else {
            return;
        };
        let params: Vec<&str> = sig.params.iter().map(|p| p.name).collect();
        for (i, a) in args.iter().enumerate() {
            let param = match a.label() {
                Some(l) => params.iter().copied().find(|p| *p == l.text),
                None => params.get(i).copied(),
            };
            if let Some(param) = param {
                let place = format!("parameter {param} of task {task}");
                self.stored(item, &place, a.value(), Store::Local);
            }
        }
    }
}

fn is_name(t: &str) -> bool {
    !t.is_empty() && t.chars().all(|c| c.is_alphanumeric() || c == '_')
}

/// D-TEMPLATE-HOLE-NOT-ADDRESSABLE at each hole without an address of a
/// stored template.
pub(crate) fn check(program: &CheckedProgram<'_>) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for (file, parse) in program.files.iter().enumerate() {
        let mut pass = Pass {
            program,
            file,
            out: Vec::new(),
        };
        for item in parse.file().items() {
            match item.kind {
                ItemKind::Var | ItemKind::Const => {
                    if let Some(b) = item.binding()
                        && let Some(name) = b.name()
                    {
                        pass.stored(&item, name.text, b.init(), Store::Fixed);
                    }
                }
                _ => pass.body(&item),
            }
        }
        out.extend(pass.out);
    }
    out
}
