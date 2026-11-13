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

/// The name `if` statement `n` exits early on (its node and its text), and
/// its block as a remedy shows it; None where `n` is no such `if`.
pub(crate) fn of_if(n: Node<'_>) -> Option<(Node<'_>, &str, String)> {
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
    Some((name.0, name.name()?.text, exit_block(only)))
}

/// Whether `guard let NAME`, written in place of the early-exit `if`
/// around byte `at` of `item`, would unwrap `NAME` to the end of the block
/// around it, so the remedy may offer it (review rv66b F5): no statement
/// after it in that block assigns `NAME` whole or lends it (`&NAME`), since
/// the guard's name is a `let` (rulings ▸ Seventy-eighth round 1). Both
/// checkers ask this of the CST, so they word one access alike
/// ([`waits_between`] asks the rest at each access). By a loop, not
/// recursion.
pub(crate) fn guard_holds(item: Node<'_>, at: usize, name: &str) -> bool {
    // The innermost `if` holding `at`, and the node whose statement it is
    // (a block, or an actor's or scene's item, whose script has none).
    let mut found = None;
    let mut cur = item;
    while let Some(c) = cur.children().find(|c| {
        let (s, e) = c.range();
        s <= at && at < e
    }) {
        if c.kind() == NodeKind::IfStmt {
            found = Some((c, cur));
        }
        cur = c;
    }
    let Some((stmt, block)) = found else {
        return false;
    };
    let after = stmt.range().1;
    let mut todo: Vec<Node<'_>> = block.children().filter(|c| c.range().0 >= after).collect();
    while let Some(n) = todo.pop() {
        let whole = |p: Option<ldh_syntax::ast::Place<'_>>| {
            p.is_some_and(|p| p.segments().is_empty() && p.base().is_some_and(|b| b.text == name))
        };
        let reassigned = match n.kind() {
            NodeKind::Assign => whole(ldh_syntax::ast::AssignStmt(n).place()),
            NodeKind::Arg => {
                let a = ldh_syntax::ast::Arg(n);
                a.is_ref() && whole(a.place())
            }
            _ => false,
        };
        if reassigned {
            return false;
        }
        todo.extend(n.children());
    }
    true
}

/// Whether a path from byte `from` of `item` (an early exit's end) to the
/// access at byte `to` may pass a node where `ends(n)` says a wait ends an
/// unwrapping (a kind some `kill` can kill: optional_waits.rs): one
/// between them, or one in a loop that starts after `from` and holds `to`,
/// whose next iteration reaches the access after it. A `guard let` at the
/// exit would not hold there, so the remedy does not offer it (review
/// rv66b F5). By a loop, not recursion.
pub(crate) fn waits_between(
    item: Node<'_>,
    (from, to): (usize, usize),
    ends: &dyn Fn(Node<'_>) -> bool,
) -> bool {
    let looped = |k: NodeKind| {
        matches!(
            k,
            NodeKind::WhileStmt | NodeKind::LoopStmt | NodeKind::RepeatStmt | NodeKind::ForStmt
        )
    };
    let mut todo = vec![item];
    while let Some(n) = todo.pop() {
        let (s, e) = n.range();
        if e <= from || s >= to {
            continue;
        }
        if s >= from && e <= to && ends(n) {
            return true;
        }
        if looped(n.kind()) && s >= from && e > to && any_node(n, ends) {
            return true;
        }
        todo.extend(n.children());
    }
    false
}

/// Whether any node of `n`'s tree is one `f` holds of.
fn any_node(n: Node<'_>, f: &dyn Fn(Node<'_>) -> bool) -> bool {
    let mut todo = vec![n];
    while let Some(n) = todo.pop() {
        if f(n) {
            return true;
        }
        todo.extend(n.children());
    }
    false
}

/// An early exit's block as a remedy shows it: `{ return }` where it is
/// that one statement, `{ … }` where it holds more.
pub(crate) fn exit_block(only: Option<&str>) -> String {
    match only {
        Some(s) if !s.contains('\n') => format!("{{ {s} }}"),
        _ => "{ … }".to_owned(),
    }
}
