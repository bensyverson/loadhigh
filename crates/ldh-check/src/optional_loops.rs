//! What a loop's body can undo of a narrowing, for D-OPTIONAL-UNCHECKED's
//! flow typing (optional_flow.rs): the walk visits a body once, so at its
//! top it drops every narrowing a later statement of the body can end,
//! as the next iteration would enter without it. A body ends a name's
//! narrowing where it assigns the name a value whose type may be none, or
//! lends it (`&b`); it ends every narrowing where it can wait.
//!
//! One walk over the item, so nested loops cost what the item does: each
//! loop's facts are merged into the loop around it when it closes.

use std::collections::{HashMap, HashSet};

use ldh_syntax::NodeKind;
use ldh_syntax::ast::{Arg, AssignStmt, Node, StmtKind};

use crate::program::{CheckedProgram, NodeKey};
use crate::ty::Ty;

/// What a loop's body can do to a narrowing.
#[derive(Default)]
pub(crate) struct LoopFacts<'a> {
    /// The names it may make none.
    pub kills: HashSet<&'a str>,
    /// Its last wait in source order, if it can wait.
    pub last_wait: Option<Node<'a>>,
}

fn is_loop(n: Node<'_>) -> bool {
    matches!(
        StmtKind::of(n.kind()),
        Some(StmtKind::While | StmtKind::Loop | StmtKind::Repeat | StmtKind::For)
    )
}

/// Each loop in `item`'s tree, by its first byte.
pub(crate) fn loop_facts<'a>(
    program: &CheckedProgram<'a>,
    file: usize,
    item: Node<'a>,
) -> HashMap<usize, LoopFacts<'a>> {
    let mut out: HashMap<usize, LoopFacts<'a>> = HashMap::new();
    // The loops the walk is inside: depth, first byte, facts so far.
    let mut open: Vec<(usize, usize, LoopFacts<'a>)> = Vec::new();
    let close = |o: (usize, usize, LoopFacts<'a>),
                 open: &mut Vec<(usize, usize, LoopFacts<'a>)>,
                 out: &mut HashMap<usize, LoopFacts<'a>>| {
        let (_, at, facts) = o;
        if let Some((_, _, parent)) = open.last_mut() {
            parent.kills.extend(facts.kills.iter().copied());
            if facts.last_wait.is_some() {
                parent.last_wait = facts.last_wait;
            }
        }
        out.insert(at, facts);
    };
    let mut stack = vec![(item, 0usize)];
    while let Some((n, depth)) = stack.pop() {
        while open.last().is_some_and(|o| o.0 >= depth) {
            let o = open.pop().expect("an open loop");
            close(o, &mut open, &mut out);
        }
        if let Some((_, _, facts)) = open.last_mut() {
            if program.effects.wait_nodes.contains(&NodeKey::of(file, n)) {
                facts.last_wait = Some(n);
            }
            if let Some(name) = killed(program, file, n) {
                facts.kills.insert(name);
            }
        }
        if is_loop(n) {
            open.push((depth, n.range().0, LoopFacts::default()));
        }
        let children: Vec<Node<'a>> = n.children().collect();
        stack.extend(children.into_iter().rev().map(|c| (c, depth + 1)));
    }
    while let Some(o) = open.pop() {
        close(o, &mut open, &mut out);
    }
    out
}

/// The name `n` may make none: `b = v` with `v` of a type that may be
/// none (any type but a reference), or `&b` (not `&b.vx`).
fn killed<'a>(program: &CheckedProgram<'a>, file: usize, n: Node<'a>) -> Option<&'a str> {
    match n.kind() {
        NodeKind::Assign => {
            let a = AssignStmt(n);
            let p = a.place()?;
            if !p.segments().is_empty() {
                return None;
            }
            let sure = a
                .value()
                .and_then(|v| program.expr_types.get(&NodeKey::of(file, v.syntax())))
                .is_some_and(|t| matches!(t, Ty::Kind(_) | Ty::Protocol(_)));
            (!sure).then(|| p.base().map(|b| b.text)).flatten()
        }
        NodeKind::Arg => {
            let a = Arg(n);
            if !a.is_ref() {
                return None;
            }
            // `&b.vx` lends a field, which cannot make `b` none.
            let p = a.place().filter(|p| p.segments().is_empty())?;
            p.base().map(|b| b.text)
        }
        _ => None,
    }
}
