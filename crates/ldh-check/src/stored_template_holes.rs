//! Which holes of a stored template have an address (03 ▸ Templates;
//! rulings ▸ Forty-eighth round 5, question 221): a name, a field path
//! (`foes[i].hp`, `b?.hp`), a table or array cell whose index has an
//! address itself (`xs[i]`, `xs[2]`), a constant (a literal, a negated
//! number) and a member (`Mood.calm`, `.calm`, `Level.map`), through
//! parentheses. Any other hole, a cast, a comparison, `&&`, `||`, `!`, a
//! bit operation, `??`, an `if` and a call of a `fn` or a built-in function
//! included, has none.
//!
//! A hole with a call of a proc or task (`rand` included), of a callable
//! with no result, or of a callee this pass does not resolve, is left to
//! D-PROC-IN-EXPRESSION, D-TASK-WITHOUT-AWAIT and D-NO-RESULT, one
//! diagnostic per cause (08 style rule 3).

use ldh_syntax::NodeKind;
use ldh_syntax::ast::{Expr, Node, UnOp};

use crate::program::{CheckedProgram, NodeKey, Resolution};
use crate::symbols::Def;
use crate::ty::Ty;

/// What a hole is, for this rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Verdict {
    Addressable,
    NoAddress,
    /// Another rule's: a call of a proc or task, of a callable with no
    /// result, or not resolved here.
    Left,
}

/// Hole `e` of a template in file `file`.
pub(crate) fn verdict(program: &CheckedProgram<'_>, file: usize, e: Expr<'_>) -> Verdict {
    let root = e.syntax();
    let mut nodes = vec![root.node];
    nodes.extend(root.node.descendants());
    let left = nodes.into_iter().any(|d| {
        let n = Node::new(d, root.source);
        match n.kind() {
            NodeKind::CallExpr => another_rules_call(program, file, n),
            NodeKind::SpawnExpr | NodeKind::AwaitExpr => true,
            _ => false,
        }
    });
    if left {
        Verdict::Left
    } else if addressable(e) {
        Verdict::Addressable
    } else {
        Verdict::NoAddress
    }
}

/// Whether `e` is a name, a field path, a cell, a constant or a member.
/// Bounded by the hole's own nesting, which the parser limits.
fn addressable(e: Expr<'_>) -> bool {
    let mut e = e;
    loop {
        e = match e {
            Expr::Name(_) | Expr::Literal(_) | Expr::Member(_) => return true,
            Expr::MapOf(_) | Expr::SceneMap(_) => return true,
            Expr::Unary(u) => {
                return u.op() == Some(UnOp::Neg) && matches!(u.operand(), Some(Expr::Literal(_)));
            }
            Expr::Paren(p) => match p.inner() {
                Some(i) => i,
                None => return false,
            },
            Expr::Field(f) => match f.base() {
                Some(b) => b,
                None => return false,
            },
            Expr::OptField(f) => match f.base() {
                Some(b) => b,
                None => return false,
            },
            Expr::Index(i) => match (i.base(), i.index()) {
                (Some(b), Some(ix)) if addressable(ix) => b,
                _ => return false,
            },
            _ => return false,
        };
    }
}

/// Whether call `n` is another rule's to report: a proc's or task's
/// (`rand` included), one typed `()`, which is D-NO-RESULT's, or one whose
/// callee this pass does not resolve (a method, a variant's payload).
fn another_rules_call(program: &CheckedProgram<'_>, file: usize, n: Node<'_>) -> bool {
    if program.expr_types.get(&NodeKey::of(file, n)) == Some(&Ty::Unit) {
        return true;
    }
    let Some(callee) = n.children().next() else {
        return true;
    };
    let bare = callee.kind() == NodeKind::NameRef;
    match program.resolutions.get(&NodeKey::of(file, callee)) {
        Some(Resolution::Item(Def::Fn | Def::Record | Def::Union | Def::Kind)) => false,
        Some(Resolution::Builtin) => callee.text().trim() == "rand",
        // A built-in's call may record no resolution (parts_shared.rs ▸
        // reads_only).
        None if bare => {
            let name = callee.text().trim();
            name == "rand" || !crate::builtins::CALLABLES.contains(&name)
        }
        _ => true,
    }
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
/// stand before it, a top-level `var` or `let` or a field default
/// (rulings ▸ Forty-seventh round 6).
pub(crate) fn fixed_remedy(e: Expr<'_>) -> String {
    let names = names_read(e);
    if names.is_empty() {
        return "keep the value in a var and name the var in the hole".to_owned();
    }
    format!(
        "keep the value in a var, update it where {} changes, and name the var in the hole",
        names.join(" or ")
    )
}
