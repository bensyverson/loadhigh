//! The early-exit shape D-OPTIONAL-UNCHECKED's remedy reads (rulings ▸
//! Seventy-sixth round 1): an `if` whose one condition is `b == none` (or
//! `none == b`) on a name, with no `else`, whose block ends by leaving
//! (`return`, `break`, `continue`, `goto`, or the trail's own `kill`). It
//! narrows nothing; an access through `b` after it in its block is offered
//! `guard let b else { return }`, the form that says what the `if` meant.
//! Both checkers read the shape alike: today's flow walk from the CST
//! (optional_clauses.rs), the elaborator from Core (elab/unchecked.rs), and
//! both show the exit's block through [`exit_block`].

use ldh_syntax::NodeKind;
use ldh_syntax::ast::{Expr, Node, Stmt};

use crate::kill_self::kills_self;
use crate::optional_conds::none_test;

/// The name `if` statement `n` exits early on, and its block as a remedy
/// shows it; None where `n` is no such `if`.
pub(crate) fn of_if(n: Node<'_>) -> Option<(&str, String)> {
    let mut conds = n.children().filter(|c| c.kind() != NodeKind::Block);
    let mut blocks = n.children().filter(|c| c.kind() == NodeKind::Block);
    let (Some(cond), None, Some(block), None) =
        (conds.next(), conds.next(), blocks.next(), blocks.next())
    else {
        return None;
    };
    let Some(Expr::Binary(b)) = Expr::cast(cond) else {
        return None;
    };
    let (Expr::Name(name), false) = none_test(b)? else {
        return None;
    };
    let stmts: Vec<Stmt<'_>> = ldh_syntax::ast::stmts_of(block).collect();
    let last = stmts.last()?.syntax();
    let leaves = match last.kind() {
        NodeKind::ReturnStmt
        | NodeKind::BreakStmt
        | NodeKind::ContinueStmt
        | NodeKind::GotoStmt => true,
        NodeKind::KillStmt => kills_self(last),
        _ => false,
    };
    if !leaves {
        return None;
    }
    let only = (stmts.len() == 1).then(|| last.text().trim());
    Some((name.name()?.text, exit_block(only)))
}

/// An early exit's block as a remedy shows it: `{ return }` where it is
/// that one statement, `{ … }` where it holds more.
pub(crate) fn exit_block(only: Option<&str>) -> String {
    match only {
        Some(s) if !s.contains('\n') => format!("{{ {s} }}"),
        _ => "{ … }".to_owned(),
    }
}
