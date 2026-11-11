//! The forward scan rule 3 of 03 ▸ Inference allows for a literal-only
//! local (literal_locals.rs), done once per item before its walk
//! ([`scan`]): every plain assignment to a bare name, and every `&name`,
//! credited to the local the name means there.
//!
//! A write belongs to a declaration, not to a name (review rv19 H1). No
//! local hides another within one callable or owner body (03 ▸ Scopes,
//! D-SHADOWS-LOCAL), so two locals of one name stand only in sibling
//! scopes, and the innermost `let` or `var` of the name visible at the
//! write is the one written. Visibility follows the checker's walk: a
//! block or a match arm opens a scope, a local is visible from the end of
//! its statement to the end of its scope, and a handler sees none of its
//! owner's script locals. A write to a name no such local holds (a field,
//! a global, a parameter, a binder) is no literal local's and is dropped.

use std::collections::HashMap;

use ldh_syntax::ast::{Arg, AssignStmt, Expr, LetStmt, LitKind, Node, UnOp, VarStmt};
use ldh_syntax::{NodeKind, SyntaxNode};

use crate::expr::parse_int;
use crate::write::fixed_num;

/// A literal's value or range: an integer, or a fixed-point value in
/// 256ths (write.rs ▸ fixed_num).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Lit {
    Int(i64, i64),
    Fixed(i64, i64),
}

/// What an item writes to one local, as far as the scan can tell.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Written {
    pub int: Option<(i64, i64)>,
    pub fixed: Option<(i64, i64)>,
    /// An assignment of a value the scan cannot read as a literal, typed
    /// only by the walk (literal_locals.rs ▸ promote_by_assignment).
    pub other: bool,
    /// An `inout` argument, `&x`.
    pub by_ref: bool,
}

/// What one write gives a local.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Given {
    Literal(Lit),
    Other,
    ByRef,
}

fn widen(range: Option<(i64, i64)>, lo: i64, hi: i64) -> Option<(i64, i64)> {
    Some(range.map_or((lo, hi), |(a, b)| (a.min(lo), b.max(hi))))
}

impl Written {
    fn add(&mut self, given: Given) {
        match given {
            Given::Literal(Lit::Int(lo, hi)) => self.int = widen(self.int, lo, hi),
            Given::Literal(Lit::Fixed(lo, hi)) => self.fixed = widen(self.fixed, lo, hi),
            Given::Other => self.other = true,
            Given::ByRef => self.by_ref = true,
        }
    }
}

/// The literal writes of one item, by the offset of the declaring name of
/// the local written ([`scan`]).
#[derive(Default)]
pub(crate) struct LiteralWrites(HashMap<usize, Written>);

impl LiteralWrites {
    /// What the item writes to the local declared by the name at `decl`.
    pub fn of(&self, decl: usize) -> Written {
        self.0.get(&decl).copied().unwrap_or_default()
    }
}

/// The locals visible at one point of the scan: each name to the stack of
/// its declarations' offsets, latest last, and for each open scope the
/// names it declared, to undo at its end. A scope's lookup and its undo
/// cost one step per name, never a scan of the scope.
#[derive(Default)]
struct Visible<'a> {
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
    fn open(&mut self, barrier: bool) {
        let hidden = barrier.then(|| std::mem::take(&mut self.names));
        self.scopes.push(Scope {
            declared: Vec::new(),
            hidden,
        });
    }

    fn close(&mut self) {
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

    fn declare(&mut self, name: &'a str, at: usize) {
        self.names.entry(name).or_default().push(at);
        if let Some(scope) = self.scopes.last_mut() {
            scope.declared.push(name);
        }
    }

    fn resolve(&self, name: &str) -> Option<usize> {
        self.names.get(name).and_then(|d| d.last()).copied()
    }
}

/// Reads every plain assignment to a bare name and every `&name` in the
/// item `node`, once, crediting each to the local it writes.
/// `rand_builtin` says whether `rand` is the built-in (no declaration of
/// the program's own takes its name). Iterative, as deep as the tree goes.
pub(crate) fn scan<'a>(node: &'a SyntaxNode, source: &'a str, rand_builtin: bool) -> LiteralWrites {
    enum Step<'a> {
        Enter(&'a SyntaxNode),
        Leave(&'a SyntaxNode),
    }
    let mut out: HashMap<usize, Written> = HashMap::new();
    let mut visible = Visible::default();
    visible.open(false);
    let mut steps = vec![Step::Enter(node)];
    while let Some(step) = steps.pop() {
        match step {
            Step::Enter(n) => {
                match n.kind {
                    NodeKind::Block | NodeKind::Arm => visible.open(false),
                    NodeKind::Handler => visible.open(true),
                    _ => {}
                }
                if let Some((name, lit)) = write(Node::new(n, source), rand_builtin)
                    && let Some(decl) = visible.resolve(name)
                {
                    out.entry(decl).or_default().add(lit);
                }
                steps.push(Step::Leave(n));
                let first = steps.len();
                steps.extend(n.nodes().map(Step::Enter));
                steps[first..].reverse();
            }
            Step::Leave(n) => match n.kind {
                NodeKind::Block | NodeKind::Arm | NodeKind::Handler => visible.close(),
                _ => {
                    if let Some(name) = declared(Node::new(n, source)) {
                        visible.declare(name.text, name.token.start);
                    }
                }
            },
        }
    }
    LiteralWrites(out)
}

/// The bare name node `n` writes and what it gives it, if `n` is a plain
/// assignment to a bare name or a `&name`.
fn write<'a>(n: Node<'a>, rand_builtin: bool) -> Option<(&'a str, Given)> {
    match n.kind() {
        NodeKind::Assign => {
            let a = AssignStmt::cast(n)?;
            if a.is_compound() {
                return None;
            }
            let p = a.place()?;
            if !p.segments().is_empty() {
                return None;
            }
            let given = a
                .value()
                .and_then(|e| literal(e, rand_builtin))
                .map_or(Given::Other, Given::Literal);
            Some((p.base()?.text, given))
        }
        NodeKind::Arg => {
            let arg = Arg::cast(n)?;
            if !arg.is_ref() {
                return None;
            }
            Some((arg.place()?.base()?.text, Given::ByRef))
        }
        _ => None,
    }
}

/// The local node `n` declares, if it is a `var` or a `let` of one name.
fn declared(n: Node<'_>) -> Option<ldh_syntax::ast::Name<'_>> {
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
        Expr::Unary(u) if u.op() == Some(UnOp::Neg) => match literal(u.operand()?, rand_builtin)? {
            Lit::Int(v, _) => v.checked_neg().map(|v| Lit::Int(v, v)),
            Lit::Fixed(v, _) => v.checked_neg().map(|v| Lit::Fixed(v, v)),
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
