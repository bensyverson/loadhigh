//! D-NEVER-NONE's fix where its test is an `if`'s whole condition (rulings
//! ▸ Hundred-twenty-first round 2): `if b != none { body }` always runs
//! its block, so the fix keeps the block's statements, a level out, and
//! deletes the rest; `if b == none { … }` never does, so the fix keeps
//! the `else` block's, or deletes the whole `if`. Both checkers report
//! the test (the flow walk for a reference named alone, optional_never.rs;
//! the elaborator for the rest), so the fix is attached here, over the
//! merged diagnostics, at the one whose span is the condition's.
//!
//! A block that declares a name (`let`, `var`, `guard let`) is left to the
//! author: unwrapped, the name would join the enclosing block's. So is a
//! chain of `else if`s when the test is always false, and any layout
//! [`crate::deletion::unwrap`] does not read.

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::ast::{Block, Clause, Expr, IfStmt, Node, Stmt};
use ldh_syntax::{NodeKind, Parse};

use crate::deletion;
use crate::optional_conds::none_test;

/// Attaches the fix to each D-NEVER-NONE of `diagnostics` that has none
/// and is the whole condition of a plain `if` in `files`.
pub(crate) fn attach(files: &[Parse], diagnostics: &mut [Diagnostic]) {
    let open = |d: &Diagnostic| d.code == Code::NeverNone && d.fixes.is_empty();
    if !diagnostics.iter().any(open) {
        return;
    }
    for parse in files {
        for n in ifs(parse) {
            let Some((test, deletions)) = fix_of(parse.source(), IfStmt(n)) else {
                continue;
            };
            let at = |d: &Diagnostic| {
                open(d)
                    && d.primary.file == parse.file_name()
                    && (d.primary.start, d.primary.end) == test
            };
            if let Some(d) = diagnostics.iter_mut().find(|d| at(d)) {
                *d = deletion::delete_all(d.clone(), parse, &deletions);
            }
        }
    }
}

/// Every `if` statement of `parse`, walked without recursion.
fn ifs(parse: &Parse) -> Vec<Node<'_>> {
    let mut out = Vec::new();
    let mut stack = vec![Node::new(parse.root(), parse.source())];
    while let Some(n) = stack.pop() {
        if n.kind() == NodeKind::IfStmt {
            out.push(n);
        }
        stack.extend(n.children());
    }
    out
}

/// A byte range of a source.
type Range = (usize, usize);

/// The range of `s`'s condition, when it is a none test alone, and the
/// deletions its fix makes.
fn fix_of(src: &str, s: IfStmt<'_>) -> Option<(Range, Vec<Range>)> {
    let branches = s.if_branches();
    let first = branches.first()?;
    let [Clause::Test(cond)] = first.clauses.as_slice() else {
        return None;
    };
    let Expr::Binary(b) = cond else { return None };
    let (_, always) = none_test(*b)?;
    let test = cond.syntax().range();
    let stmt = s.0.range();
    let kept = if always {
        Some(first.block)
    } else {
        match branches.as_slice() {
            [_] => None,
            [_, otherwise] if otherwise.clauses.is_empty() => Some(otherwise.block),
            _ => return None,
        }
    };
    let deletions = match kept.and_then(|b| statements(b)) {
        Some(keep) => {
            if declares(kept?) {
                return None;
            }
            deletion::unwrap(src, stmt, keep)?
        }
        None => vec![deletion::range(src, stmt.0, stmt.1)],
    };
    Some((test, deletions))
}

/// The bytes from the first statement of `b` to the end of its last.
fn statements(b: Block<'_>) -> Option<(usize, usize)> {
    let stmts: Vec<Stmt<'_>> = b.stmts().collect();
    let (first, last) = (stmts.first()?, stmts.last()?);
    Some((first.syntax().range().0, last.syntax().range().1))
}

/// Whether `b` declares a name at its top: a `let`, a `var` or a `guard`.
fn declares(b: Block<'_>) -> bool {
    b.stmts()
        .any(|s| matches!(s, Stmt::Let(_) | Stmt::Var(_) | Stmt::Guard(_)))
}
