//! What the flow walk (optional_flow.rs) needs to judge a call that never
//! returns (rulings ▸ Hundred-twenty-fourth round 2, question 983 (b)):
//! each call of a declared callable that ends its caller's path when the
//! callee cannot return, and an order of the callables that walks every
//! callee before its callers.

use std::collections::HashMap;

use super::body::Body;
use super::calls::{Call, Callee};
use super::local::Local;
use super::site::CallPos;
use crate::program::NodeKey;

/// The program's own callable `c` calls, by its index among the bodies.
/// A std module's member, a left-out default and an unknown name are no
/// such callable.
fn callee(c: &Call<'_>, index: &HashMap<&str, usize>) -> Option<usize> {
    match c.callee {
        Callee::User(_) => index.get(c.name).copied(),
        _ => None,
    }
}

/// Each call of a declared callable that runs whenever the statement it
/// stands in does, to its callee's item: a statement, an `await`, the
/// whole value of a `let`, `var` or assignment, or a `match` arm's whole
/// expression. A call inside a larger expression may be skipped (by `&&`,
/// `||`, `??` or an if-expression's branches), so it ends no path; only a
/// `fn` may stand there (D-PROC-IN-EXPRESSION).
pub(crate) fn whole_calls(
    bodies: &[Body<'_>],
    locals: &[Local<'_>],
    index: &HashMap<&str, usize>,
) -> HashMap<NodeKey, NodeKey> {
    let mut out = HashMap::new();
    for (b, l) in bodies.iter().zip(locals) {
        for c in l.calls.iter().filter(|c| c.pos != CallPos::Inner) {
            if let Some(j) = callee(c, index) {
                out.insert(NodeKey::of(b.file, c.node), bodies[j].key);
            }
        }
    }
    out
}

/// Every declared callable's item, each callee before its callers. A
/// cycle (D-RECURSION's) is cut where it closes: the callee met on the
/// stack comes after its caller. By an explicit stack, so a long chain of
/// calls takes no Rust stack; each call is followed once.
pub(crate) fn callees_first(
    bodies: &[Body<'_>],
    locals: &[Local<'_>],
    index: &HashMap<&str, usize>,
) -> Vec<NodeKey> {
    // Whether each body has been reached: on the stack, or placed.
    let mut seen = vec![false; bodies.len()];
    let mut starts: Vec<usize> = index.values().copied().collect();
    starts.sort_unstable();
    let mut out = Vec::with_capacity(starts.len());
    for start in starts {
        if std::mem::replace(&mut seen[start], true) {
            continue;
        }
        // (body, the index of the next call to follow).
        let mut stack = vec![(start, 0usize)];
        while let Some(top) = stack.last_mut() {
            let (i, next) = *top;
            match locals[i].calls.get(next) {
                Some(c) => {
                    top.1 += 1;
                    if let Some(j) = callee(c, index)
                        && !std::mem::replace(&mut seen[j], true)
                    {
                        stack.push((j, 0));
                    }
                }
                None => {
                    out.push(bodies[i].key);
                    stack.pop();
                }
            }
        }
    }
    out
}
