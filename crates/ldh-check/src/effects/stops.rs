//! The calls and `emit`s that may stop the trail they run on (04 §3,
//! Revision 72; Fiftieth round 1): a call of a callable whose body, or a
//! callee's, holds a `goto` or the trail's own `kill` (`kill self`, a bare
//! `kill`), and an `emit` of an event some handler of which can kill, since
//! that handler may kill the emitting slot. Each is a way out of a `race`
//! or `par` around it, where its `finally` may run (optional_finally.rs;
//! review rv29 F8). Read from the statements local.rs recorded and the
//! calls between bodies, not walked again.

use std::collections::{HashMap, HashSet};

use ldh_syntax::NodeKind;

use super::body::Body;
use super::calls::Callee;
use super::local::Local;
use crate::kill_self::kills_self;
use crate::program::NodeKey;

pub(crate) fn stop_nodes(
    bodies: &[Body<'_>],
    locals: &[Local<'_>],
    index: &HashMap<&str, usize>,
) -> HashSet<NodeKey> {
    let stops = closed(locals, index, |l| {
        l.stmts.iter().any(|s| match s.node.kind() {
            NodeKind::GotoStmt => true,
            NodeKind::KillStmt => kills_self(s.node),
            _ => false,
        })
    });
    let kills = closed(locals, index, |l| {
        l.stmts.iter().any(|s| s.node.kind() == NodeKind::KillStmt)
    });
    let killing_events: HashSet<&str> = bodies
        .iter()
        .zip(&kills)
        .filter(|(b, k)| **k && b.event.is_some())
        .filter_map(|(b, _)| b.event)
        .collect();
    let mut out = HashSet::new();
    for (b, l) in bodies.iter().zip(locals) {
        for c in &l.calls {
            if matches!(c.callee, Callee::User(_)) && index.get(c.name).is_some_and(|&j| stops[j]) {
                out.insert(NodeKey::of(b.file, c.node));
            }
        }
        for s in &l.stmts {
            if s.node.kind() == NodeKind::EmitStmt
                && s.node
                    .words()
                    .nth(1)
                    .is_some_and(|w| killing_events.contains(w.text))
            {
                out.insert(NodeKey::of(b.file, s.node));
            }
        }
    }
    out
}

/// Whether each body does what `direct` says, itself or through a declared
/// callee, at any depth (a cycle is D-RECURSION's; it is followed once).
fn closed(
    locals: &[Local<'_>],
    index: &HashMap<&str, usize>,
    direct: impl Fn(&Local<'_>) -> bool,
) -> Vec<bool> {
    let callee = |c: &super::calls::Call<'_>| {
        matches!(c.callee, Callee::User(_))
            .then(|| index.get(c.name).copied())
            .flatten()
    };
    // None: not reached; Some(false): false so far, or on the stack.
    let mut out: Vec<Option<bool>> = vec![None; locals.len()];
    for start in 0..locals.len() {
        // An explicit stack, so a long chain of calls takes no Rust stack:
        // (body, the index of the next call to follow).
        let mut stack = vec![(start, 0usize)];
        while let Some((i, next)) = stack.pop() {
            let calls = &locals[i].calls;
            if next == 0 {
                if out[i].is_some() {
                    continue;
                }
                out[i] = Some(direct(&locals[i]));
                if out[i] == Some(true) {
                    continue;
                }
            } else if callee(&calls[next - 1]).is_some_and(|j| out[j] == Some(true)) {
                out[i] = Some(true);
                continue;
            }
            let found = calls[next..]
                .iter()
                .enumerate()
                .find_map(|(k, c)| callee(c).map(|j| (next + k, j)));
            if let Some((k, j)) = found {
                stack.push((i, k + 1));
                if out[j].is_none() {
                    stack.push((j, 0));
                }
            }
        }
    }
    out.into_iter().map(|b| b == Some(true)).collect()
}
