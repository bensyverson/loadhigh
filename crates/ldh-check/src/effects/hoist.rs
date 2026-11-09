//! D-PROC-IN-EXPRESSION, with the fix that hoists the call into a `let` on
//! the line before its statement (03 ▸ Where a proc may be called).
//!
//! A fix must never change meaning (08 ▸ Style guide 5), so the fix is
//! withheld, and the diagnostic kept, wherever the hoisted call would run
//! when or as often as the original would not: under `&&` or `||`, inside
//! an if-expression, in a `while` condition (evaluated each iteration), in
//! a `wait until` condition (each tick), and in an `else if` condition
//! (only when the branches before it fail). The hoisted local takes a name
//! no file of the program uses, so it captures nothing.

use std::collections::HashSet;

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::ast::{Node, StmtKind};
use ldh_syntax::{NodeKind, TokenKind};

use super::body::Body;
use super::callables::{Context, head};
use super::calls::Call;
use super::walk::path_to;

pub(crate) fn proc_in_expression(
    ctx: &Context<'_, '_>,
    body: &Body<'_>,
    call: &Call<'_>,
) -> Diagnostic {
    let text = call.node.text();
    let (start, end) = call.node.range();
    let path: Vec<Node<'_>> = body
        .stmts
        .iter()
        .map(|s| path_to(s.syntax(), (start, end), call.node.kind()))
        .find(|p| !p.is_empty())
        .unwrap_or_default();
    let at = path.iter().rposition(|n| StmtKind::of(n.kind()).is_some());
    let stmt = at.map(|i| path[i]);
    let local = fresh_name(ctx, call.name);
    let expr = stmt.map_or(text.to_owned(), |s| {
        let h = head(s.text());
        if s.text().contains('{') {
            format!("{h} {{ … }}")
        } else {
            h
        }
    });
    let d = body.diagnostic(
        Code::ProcInExpression,
        start,
        end,
        &[("call", text), ("expr", &expr), ("local", &local)],
    );
    let (Some(stmt), Some(at)) = (stmt, at) else {
        return d;
    };
    if !hoistable(stmt, &path[at + 1..], start) {
        return d;
    }
    let src = body.parse.source();
    let s0 = stmt.range().0;
    let line_start = src[..s0].rfind('\n').map_or(0, |i| i + 1);
    let indent = &src[line_start..s0];
    if !indent.chars().all(|c| c == ' ' || c == '\t') {
        return d;
    }
    d.with_fix(
        body.parse.span(s0, s0),
        "",
        format!("let {local} = {text}\n{indent}"),
    )
    .and_then(|d| d.with_fix(body.parse.span(start, end), text, local.clone()))
    .expect("a hoisting fix")
}

/// Whether a call at offset `call` in statement `stmt`, reached through
/// `inner` (the nodes below the statement), runs exactly once, before the
/// statement's other effects, when the statement runs.
fn hoistable(stmt: Node<'_>, inner: &[Node<'_>], call: usize) -> bool {
    let conditional = inner.iter().any(|n| match n.kind() {
        NodeKind::IfExpr => true,
        NodeKind::BinExpr => n.has_token(TokenKind::AmpAmp) || n.has_token(TokenKind::PipePipe),
        _ => false,
    });
    if conditional {
        return false;
    }
    match StmtKind::of(stmt.kind()) {
        Some(StmtKind::While | StmtKind::Wait) => false,
        // Past the first block, the call is in an `else if` condition.
        Some(StmtKind::If) => stmt
            .child(NodeKind::Block)
            .is_none_or(|b| call < b.range().0),
        _ => true,
    }
}

/// A name for the hoisted local that no file of the program uses: the
/// callee's first letter, then that letter numbered.
fn fresh_name(ctx: &Context<'_, '_>, callee: &str) -> String {
    let mut used: HashSet<&str> = HashSet::new();
    let mut files = HashSet::new();
    for b in ctx.bodies {
        if files.insert(b.file) {
            used.extend(words(b.parse.source()));
        }
    }
    let first = callee
        .chars()
        .next()
        .filter(|c| c.is_ascii_alphabetic())
        .map_or("v".to_owned(), |c| c.to_ascii_lowercase().to_string());
    std::iter::once(first.clone())
        .chain((2..).map(|i| format!("{first}{i}")))
        .find(|n| !used.contains(n.as_str()))
        .expect("an unused name")
}

/// The identifier-shaped words of `src`.
fn words(src: &str) -> impl Iterator<Item = &str> {
    src.split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .filter(|w| !w.is_empty())
}
