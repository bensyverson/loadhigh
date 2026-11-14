//! Kills through a pool parameter (03 ▸ Pool parameters; rulings ▸
//! Thirty-first round 3): a callee that kills a member of a pool it is
//! passed kills in that parameter, and the fact is attributed at each call
//! to the pool passed, which makes that pool's kind killable for
//! D-REF-ACROSS-WAIT as a `kill` statement does. A callee that passes its
//! own pool parameter on to one that kills in it kills in it too. An
//! argument in parentheses or an `if` is every pool it can be (review
//! rv66c F1).
//!
//! A kill counts as one in parameter `n` when what it kills has the
//! parameter's element type: its kind, its protocol, or, for `pool Actor`,
//! anything. That over-approximates (a kill of another reference of that
//! type counts too); the kill's own kind or protocol is refwait.rs ▸
//! killable's as before, except a kill of an `Actor` in a callee taking
//! `pool Actor`, which is this file's alone: elsewhere a kill of an `Actor`
//! makes every kind killable, here only the pools passed.

use std::collections::HashSet;

use ldh_syntax::NodeKind;
use ldh_syntax::ast::{Arg, Node};

use super::body::{Body, BodyKind};
use super::calls::Callee;
use super::local::{Killed, Local};
use super::refwait::Killable;
use crate::program::{CheckedProgram, NodeKey, Resolution};
use crate::symbols::Def;
use crate::ty::Ty;

/// A callable and the index of one of its parameters.
type Param<'a> = (&'a str, usize);

/// The root protocol every kind conforms to, which `pool Actor` names.
pub(super) const ROOT_PROTOCOL: &str = "Actor";

/// The element type of callable `name`'s parameter `i` where it is a pool.
fn pool_param<'p>(program: &'p CheckedProgram<'_>, name: &str, i: usize) -> Option<&'p Ty> {
    match &program.symbols.callables.get(name)?.params.get(i)?.ty {
        Ty::Array(e, None) if matches!(**e, Ty::Kind(_) | Ty::Protocol(_)) => Some(e),
        _ => None,
    }
}

/// Whether kill `k` in body `b` is a kill in one of its pool parameters:
/// `b` is a proc or a task with a pool parameter whose element `k` can be
/// a member of.
pub(super) fn kills_in_a_param(program: &CheckedProgram<'_>, b: &Body<'_>, k: &Killed) -> bool {
    if !matches!(b.kind, BodyKind::Proc | BodyKind::Task) {
        return false;
    }
    let n = program
        .symbols
        .callables
        .get(b.name)
        .map_or(0, |c| c.params.len());
    (0..n).any(|i| pool_param(program, b.name, i).is_some_and(|elem| kills_member(k, elem)))
}

/// Whether a kill of `k` can be of a member of a pool of `elem`.
fn kills_member(k: &Killed, elem: &Ty) -> bool {
    match (k, elem) {
        (_, Ty::Protocol(p)) if p == ROOT_PROTOCOL => true,
        (Killed::Kind(a), Ty::Kind(b)) | (Killed::Protocol(a), Ty::Protocol(b)) => a == b,
        _ => false,
    }
}

/// Argument `i` of call `call`: the names it can be, through parentheses
/// and `if` (pool_param.rs ▸ arg_names).
fn arg_names<'a>(call: Node<'a>, i: usize) -> Vec<Node<'a>> {
    let Some(args) = call
        .node
        .descendants()
        .into_iter()
        .find(|d| d.kind == NodeKind::Args)
    else {
        return Vec::new();
    };
    Node::new(args, call.source)
        .children()
        .filter(|c| c.kind() == NodeKind::Arg)
        .nth(i)
        .and_then(Arg::cast)
        .and_then(|a| a.value())
        .map_or_else(Vec::new, crate::pool_param::arg_names)
}

/// Adds each kind a callee kills in through a pool parameter, at each call
/// that passes it a declared pool.
pub(super) fn add(
    program: &CheckedProgram<'_>,
    bodies: &[Body<'_>],
    locals: &[Local<'_>],
    out: &mut Killable,
) {
    let callable = |b: &Body<'_>| matches!(b.kind, BodyKind::Proc | BodyKind::Task);
    let mut kills_in: HashSet<Param<'_>> = HashSet::new();
    for (b, l) in bodies.iter().zip(locals).filter(|(b, _)| callable(b)) {
        let n = program
            .symbols
            .callables
            .get(b.name)
            .map_or(0, |c| c.params.len());
        for i in 0..n {
            if let Some(elem) = pool_param(program, b.name, i)
                && l.kills.iter().any(|(k, _)| kills_member(k, elem))
            {
                kills_in.insert((b.name, i));
            }
        }
    }
    // Until no caller's parameter is newly killed in: each call that
    // passes a declared pool to such a parameter kills its kind, and one
    // that passes the caller's own pool parameter kills in that.
    loop {
        let mut more = Vec::new();
        for (b, l) in bodies.iter().zip(locals) {
            for c in &l.calls {
                if !matches!(c.callee, Callee::User(Def::Proc | Def::Task)) {
                    continue;
                }
                let killed = kills_in.iter().filter(|(f, _)| *f == c.name);
                for arg in killed.flat_map(|&(_, i)| arg_names(c.node, i)) {
                    let word = arg.words().next().map_or("", |w| w.text);
                    match program.resolutions.get(&NodeKey::of(b.file, arg)) {
                        Some(Resolution::Item(Def::Pool)) => {
                            if let Some(p) = program.symbols.pools.get(word) {
                                let at = (b.file, c.node.range().0);
                                out.entry(p.kind.to_owned()).or_insert(at);
                            }
                        }
                        Some(Resolution::Param) if callable(b) => {
                            let params = program.symbols.callables.get(b.name);
                            let j =
                                params.and_then(|s| s.params.iter().position(|p| p.name == word));
                            if let Some(j) = j
                                && pool_param(program, b.name, j).is_some()
                                && !kills_in.contains(&(b.name, j))
                            {
                                more.push((b.name, j));
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        if more.is_empty() {
            break;
        }
        kills_in.extend(more);
    }
}
