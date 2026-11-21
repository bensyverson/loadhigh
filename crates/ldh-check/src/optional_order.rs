//! The flow walk's order over the program's items (optional_flow.rs has
//! the walk): the callables first, each callee before its callers, so a
//! call of one that cannot return ends its caller's path (rulings ▸
//! Hundred-twenty-fourth round 2, question 983 (b)).

use std::cell::{OnceCell, RefCell};
use std::collections::{HashMap, HashSet};

use ldh_diag::Diagnostic;
use ldh_syntax::ast::{Item, Node};

use super::{Flow, Visible, Walk, loop_facts, never};
use crate::program::{CheckedProgram, NodeKey};

/// D-OPTIONAL-UNCHECKED at each unchecked access through an optional
/// reference, and D-NO-RETURN and D-ELSE-MUST-LEAVE, whose judgment of
/// what leaves is this walk's. The callables are walked first, each callee
/// before its callers (effects ▸ call_order.rs), so a call of one that
/// cannot return (every path of it ends in a `goto`, its trail's own
/// `kill`, a loop with no exit or another such call) ends the caller's
/// path, as Swift's `Never` (question 983 (b)); then every other item.
/// Each item is walked once, and its diagnostics keep source order.
pub(crate) fn check(program: &CheckedProgram<'_>) -> Vec<Diagnostic> {
    let consts = OnceCell::new();
    let mut items = Vec::new();
    let mut at: HashMap<NodeKey, usize> = HashMap::new();
    for (file, parse) in program.files.iter().enumerate() {
        for item in parse.file().items() {
            let root = Node::new(item.syntax(), item.source_text());
            at.insert(NodeKey::of(file, root), items.len());
            items.push((file, item));
        }
    }
    let mut order: Vec<usize> = Vec::with_capacity(items.len());
    let mut queued = vec![false; items.len()];
    for k in &program.effects.callees_first {
        if let Some(&i) = at.get(k)
            && !std::mem::replace(&mut queued[i], true)
        {
            order.push(i);
        }
    }
    order.extend((0..items.len()).filter(|&i| !queued[i]));
    let mut cannot_return = HashSet::new();
    let mut outs: Vec<Vec<Diagnostic>> = vec![Vec::new(); items.len()];
    for i in order {
        let (file, item) = items[i];
        let (out, returns) = walk_item(program, &consts, &cannot_return, file, item);
        outs[i] = out;
        if !returns && item.callable().is_some() {
            let root = Node::new(item.syntax(), item.source_text());
            cannot_return.insert(NodeKey::of(file, root));
        }
    }
    outs.concat()
}

/// The diagnostics of one item's walk, and whether it may return: a path
/// reaches its end or a `return`, or the walk could not follow one.
fn walk_item<'a>(
    program: &CheckedProgram<'a>,
    consts: &OnceCell<crate::const_values::ConstValues<'a>>,
    cannot_return: &HashSet<NodeKey>,
    file: usize,
    item: Item<'a>,
) -> (Vec<Diagnostic>, bool) {
    let parse = &program.files[file];
    let root = Node::new(item.syntax(), item.source_text());
    let mut walk = Walk {
        program,
        file,
        item,
        taken: crate::optional_judge::Taken::new(item.syntax().text(item.source_text())),
        state: Some(Flow::default()),
        waits: 0,
        reasons: HashMap::new(),
        visible: Visible::default(),
        loops: loop_facts(program, file, root),
        lasting: RefCell::default(),
        breaks: Vec::new(),
        finals: Vec::new(),
        touched: Vec::new(),
        exits: Vec::new(),
        exit_index: std::cell::OnceCell::new(),
        guarded: Vec::new(),
        branch_lets: Vec::new(),
        marks: Vec::new(),
        out: Vec::new(),
        depth: 0,
        truncated: false,
        cannot_return,
        returned: false,
        consts,
    };
    walk.visible.open(false);
    walk.node(root);
    let ends = walk.state.is_some();
    if ends && !walk.truncated {
        walk.out.extend(crate::no_return::at_end(parse, &item));
    }
    never::settle_fixes(&mut walk.out);
    let returns = ends || walk.returned || walk.truncated;
    (walk.out, returns)
}
