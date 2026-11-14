//! The early-exit shape D-OPTIONAL-UNCHECKED's remedy reads (rulings ▸
//! Seventy-sixth round 1): an `if` whose one condition is `b == none` (or
//! `none == b`) on a name, with no `else`, whose block ends by leaving
//! (`return`, `break`, `continue`, `goto`, or the trail's own `kill`). It
//! narrows nothing; an access through `b` after it in its block is offered
//! `guard let b else { return }`, the form that says what the `if` meant.
//! Both checkers read the shape alike: today's flow walk from the CST
//! (optional_clauses.rs), the elaborator from Core (elab/unchecked.rs), and
//! both show the exit's block through [`exit_block`].

use std::collections::HashMap;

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

/// An early exit's block as a remedy shows it: `{ return }` where it is
/// that one statement, `{ … }` where it holds more.
pub(crate) fn exit_block(only: Option<&str>) -> String {
    match only {
        Some(s) if !s.contains('\n') => format!("{{ {s} }}"),
        _ => "{ … }".to_owned(),
    }
}

/// What the early-exit remedy asks of an item's tree, built by one walk of
/// it so that each exit and each access asks in logarithmic time rather
/// than rescanning the item (index, never scan): [`Self::guard_holds`] and
/// [`Self::waits_between`]. Both checkers ask it of the CST, so they word
/// one access alike.
pub(crate) struct ExitIndex<'a> {
    /// The item's byte range.
    range: (usize, usize),
    /// Each `if` of the item, in source order.
    ifs: Vec<IfAt>,
    /// The first byte of each node that assigns a name whole or lends it,
    /// by name, in source order.
    rebinds: HashMap<&'a str, Vec<usize>>,
    /// The range of each node where a wait ends an unwrapping (a kind some
    /// `kill` can kill: optional_waits.rs), in source order.
    waits: Vec<(usize, usize)>,
    /// Each loop of the item, in source order.
    loops: Vec<LoopAt>,
}

/// An `if` of an item: its range, the end of the node whose statement it
/// is (a block, or an actor's or scene's item, whose script has none), and
/// the `if` around it, as an index into [`ExitIndex::ifs`].
struct IfAt {
    start: usize,
    end: usize,
    block_end: usize,
    outer: Option<usize>,
}

/// A loop of an item: its range, the loop around it (an index into
/// [`ExitIndex::loops`]), and whether any node of its tree is a wait.
struct LoopAt {
    start: usize,
    end: usize,
    outer: Option<usize>,
    waits: bool,
}

/// One node of the index's walk, with the end of its parent and the `if`
/// and the loop around it.
type Todo<'a> = (Node<'a>, usize, Option<usize>, Option<usize>);

impl<'a> ExitIndex<'a> {
    /// The index of `item`'s tree, where `is_wait(n)` says whether a wait
    /// at node `n` ends an unwrapping. By a loop, not recursion.
    pub(crate) fn new(item: Node<'a>, is_wait: &dyn Fn(Node<'_>) -> bool) -> Self {
        let mut ix = ExitIndex {
            range: item.range(),
            ifs: Vec::new(),
            rebinds: HashMap::new(),
            waits: Vec::new(),
            loops: Vec::new(),
        };
        // Children are pushed reversed, so nodes pop in source order.
        let mut todo: Vec<Todo<'a>> = vec![(item, item.range().1, None, None)];
        // The item is no statement of a block; the nodes under it may be.
        let mut root = true;
        while let Some((n, block_end, outer_if, outer_loop)) = todo.pop() {
            let (start, end) = n.range();
            let stmt = !std::mem::take(&mut root);
            let mut inner_if = outer_if;
            let mut inner_loop = outer_loop;
            match n.kind() {
                NodeKind::IfStmt if stmt => {
                    inner_if = Some(ix.ifs.len());
                    ix.ifs.push(IfAt {
                        start,
                        end,
                        block_end,
                        outer: outer_if,
                    });
                }
                NodeKind::WhileStmt
                | NodeKind::LoopStmt
                | NodeKind::RepeatStmt
                | NodeKind::ForStmt => {
                    inner_loop = Some(ix.loops.len());
                    ix.loops.push(LoopAt {
                        start,
                        end,
                        outer: outer_loop,
                        waits: false,
                    });
                }
                NodeKind::Assign => {
                    if let Some(b) = whole(ldh_syntax::ast::AssignStmt(n).place()) {
                        ix.rebinds.entry(b).or_default().push(start);
                    }
                }
                NodeKind::Arg => {
                    let a = ldh_syntax::ast::Arg(n);
                    if let Some(b) = whole(a.place()).filter(|_| a.is_ref()) {
                        ix.rebinds.entry(b).or_default().push(start);
                    }
                }
                _ => {}
            }
            if is_wait(n) {
                ix.waits.push((start, end));
                // Marks the loops around it, up to one already marked,
                // whose own are.
                let mut k = inner_loop;
                while let Some(i) = k.filter(|&i| !ix.loops[i].waits) {
                    ix.loops[i].waits = true;
                    k = ix.loops[i].outer;
                }
            }
            let at = todo.len();
            todo.extend(n.children().map(|c| (c, end, inner_if, inner_loop)));
            todo[at..].reverse();
        }
        ix
    }

    /// Whether byte `at` is in this index's item.
    pub(crate) fn covers(&self, at: usize) -> bool {
        (self.range.0..self.range.1).contains(&at)
    }

    /// Whether `guard let NAME`, written in place of the innermost early-exit
    /// `if` holding byte `at`, would unwrap `NAME` to the end of the block
    /// around it, so the remedy may offer it (review rv66b F5): no statement
    /// after it in that block assigns `NAME` whole or lends it (`&NAME`),
    /// since the guard's name is a `let` (rulings ▸ Seventy-eighth round 1).
    /// [`Self::waits_between`] asks the rest at each access.
    pub(crate) fn guard_holds(&self, at: usize, name: &str) -> bool {
        // The last `if` starting at or before `at`; where it ends before
        // `at`, the innermost `if` holding `at` is one around it.
        let mut k = self.ifs.partition_point(|f| f.start <= at).checked_sub(1);
        while let Some(i) = k {
            if at < self.ifs[i].end {
                break;
            }
            k = self.ifs[i].outer;
        }
        let Some(f) = k.map(|i| &self.ifs[i]) else {
            return false;
        };
        let Some(starts) = self.rebinds.get(name) else {
            return true;
        };
        let first = starts.partition_point(|&s| s < f.end);
        !starts.get(first).is_some_and(|&s| s < f.block_end)
    }

    /// Whether a path from byte `from` (an early exit's end) to the access
    /// at byte `to` may pass a wait that ends an unwrapping, where
    /// `killable` says the unwrapped value's kind can be killed at all: one
    /// between them, or one in a loop that starts after `from` and holds
    /// `to`, whose next iteration reaches the access after it. A `guard
    /// let` at the exit would not hold there, so the remedy does not offer
    /// it (review rv66b F5).
    pub(crate) fn waits_between(&self, (from, to): (usize, usize), killable: bool) -> bool {
        if !killable {
            return false;
        }
        // A wait inside [from, to]. Those that start there and end past
        // `to` hold `to`, so they nest: few are passed over.
        let first = self.waits.partition_point(|w| w.0 < from);
        let between = self.waits[first..]
            .iter()
            .take_while(|w| w.0 < to)
            .any(|&(s, e)| e <= to && e > from && s < to);
        if between {
            return true;
        }
        // The loops holding `to` that start at or after `from`: from the
        // last loop starting before `to`, out through the loops around it.
        let mut k = self.loops.partition_point(|l| l.start < to).checked_sub(1);
        while let Some(i) = k {
            let l = &self.loops[i];
            if l.start < from {
                break;
            }
            if l.end > to && l.waits {
                return true;
            }
            k = l.outer;
        }
        false
    }
}

/// The name a place is, where it is a name whole (no field, no subscript).
fn whole(p: Option<ldh_syntax::ast::Place<'_>>) -> Option<&str> {
    let p = p?;
    if !p.segments().is_empty() {
        return None;
    }
    p.base().map(|b| b.text)
}
