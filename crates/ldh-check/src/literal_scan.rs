//! What the walk reads of literals by their text, and the locals visible
//! at a point of an item, which optional_flow.rs keys its facts by.
//!
//! No local hides another within one callable or owner body (03 ▸ Scopes,
//! D-SHADOWS-LOCAL), so two locals of one name stand only in sibling
//! scopes, and the innermost `let` or `var` of the name visible at a point
//! is the one meant. Visibility follows the checker's walk: a block or a
//! match arm opens a scope, a local is visible from the end of its
//! statement to the end of its scope, and a handler sees none of its
//! owner's script locals.

use std::collections::HashMap;

use ldh_syntax::NodeKind;
use ldh_syntax::ast::{Expr, LetStmt, LitKind, Node, UnOp, VarStmt};

use crate::expr::parse_int;
use crate::write::fixed_num;

/// A literal's value or range: an integer, or a fixed-point value in
/// 256ths (write.rs ▸ fixed_num).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Lit {
    Int(i64, i64),
    Fixed(i64, i64),
}

/// The locals visible at one point of the scan: each name to the stack of
/// its declarations' offsets, latest last, and for each open scope the
/// names it declared, to undo at its end. A scope's lookup and its undo
/// cost one step per name, never a scan of the scope. optional_flow.rs
/// keys its facts by declaration with it too.
#[derive(Default)]
pub(crate) struct Visible<'a> {
    names: HashMap<&'a str, Vec<usize>>,
    scopes: Vec<Scope<'a>>,
}

struct Scope<'a> {
    declared: Vec<&'a str>,
    /// For a handler's scope, the owner's locals it hides, restored at its
    /// end.
    hidden: Option<HashMap<&'a str, Vec<usize>>>,
}

impl<'a> Visible<'a> {
    pub(crate) fn open(&mut self, barrier: bool) {
        let hidden = barrier.then(|| std::mem::take(&mut self.names));
        self.scopes.push(Scope {
            declared: Vec::new(),
            hidden,
        });
    }

    pub(crate) fn close(&mut self) {
        let Some(scope) = self.scopes.pop() else {
            return;
        };
        for name in scope.declared {
            if let Some(decls) = self.names.get_mut(name) {
                decls.pop();
            }
        }
        if let Some(hidden) = scope.hidden {
            self.names = hidden;
        }
    }

    pub(crate) fn declare(&mut self, name: &'a str, at: usize) {
        self.names.entry(name).or_default().push(at);
        if let Some(scope) = self.scopes.last_mut() {
            scope.declared.push(name);
        }
    }

    pub(crate) fn resolve(&self, name: &str) -> Option<usize> {
        self.names.get(name).and_then(|d| d.last()).copied()
    }
}

/// The local node `n` declares, if it is a `var` or a `let` of one name.
pub(crate) fn declared(n: Node<'_>) -> Option<ldh_syntax::ast::Name<'_>> {
    match n.kind() {
        NodeKind::VarStmt => VarStmt(n).name(),
        NodeKind::LetStmt => LetStmt(n)
            .pattern()
            .and_then(crate::implicit::single_binder),
        _ => None,
    }
}

/// The value of a literal-only expression the scan reads: an integer or
/// fixed-point literal, negated or parenthesized, or `rand` on two integer
/// literals (its range).
pub(crate) fn literal(e: Expr<'_>, rand_builtin: bool) -> Option<Lit> {
    match e {
        Expr::Literal(l) => match l.kind() {
            LitKind::Int => parse_int(l.text()).map(|v| Lit::Int(v, v)),
            LitKind::Fixed => fixed_num(l.text()).map(|v| Lit::Fixed(v, v)),
            _ => None,
        },
        // A negated fixed-point literal is read with its sign, since px's
        // least value, `-32768.0`, negates a value px does not hold (review
        // rv40 F1).
        Expr::Unary(u) if u.op() == Some(UnOp::Neg) => match u.operand()? {
            Expr::Literal(l) if l.kind() == LitKind::Fixed => {
                fixed_num(&format!("-{}", l.text())).map(|v| Lit::Fixed(v, v))
            }
            operand => match literal(operand, rand_builtin)? {
                Lit::Int(v, _) => v.checked_neg().map(|v| Lit::Int(v, v)),
                Lit::Fixed(v, _) => v.checked_neg().map(|v| Lit::Fixed(v, v)),
            },
        },
        Expr::Paren(p) => literal(p.inner()?, rand_builtin),
        Expr::Call(_) if rand_builtin => rand_bounds(e).map(|(a, b)| Lit::Int(a.min(b), a.max(b))),
        _ => None,
    }
}

/// The bounds of `rand(a, b)` when both are integer literals.
pub(crate) fn rand_bounds(e: Expr<'_>) -> Option<(i64, i64)> {
    let Expr::Call(c) = e else { return None };
    let Some(Expr::Name(n)) = c.callee() else {
        return None;
    };
    if n.name()?.text != "rand" {
        return None;
    }
    let args: Vec<_> = c.args().collect();
    let [a, b] = args.as_slice() else {
        return None;
    };
    if a.label().is_some() || b.label().is_some() {
        return None;
    }
    match (literal(a.value()?, false)?, literal(b.value()?, false)?) {
        (Lit::Int(a, _), Lit::Int(b, _)) => Some((a, b)),
        _ => None,
    }
}
