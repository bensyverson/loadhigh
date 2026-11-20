//! The graph of D-EVENT-CYCLE (emit_cycles.rs builds it), whose nodes are
//! events, callables and defaults: an event's handlers lead to what their
//! entry blocks emit and call (a default a construction leaves out is a call
//! of its body), and a callable to what its own prefix does. Split
//! into strongly connected sets in one pass (Tarjan's, iterating, so a long
//! chain costs no call stack); each set that holds an event holds a cycle
//! of events, reported once, at its first edge from a handler in source
//! order, with the cycle through it. A set of callables and defaults alone
//! is D-RECURSION's.

use std::collections::VecDeque;

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::ast::Node;

use super::callables::Context;
use super::walk;

/// A node of the graph.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Key<'a> {
    Event(&'a str),
    Callable(&'a str),
    /// A default a construction, call or spawn leaves out, by its body's
    /// index (starts.rs).
    Default(usize),
}

/// What a body's wait-free prefix reaches: an event it emits or a callable
/// it calls, at node `site` (the `emit` or the call).
#[derive(Clone, Copy)]
pub(super) struct Hit<'a> {
    pub to: Key<'a>,
    pub site: Node<'a>,
}

/// An edge of the graph, from node `from` to node `to`, at `site` in body
/// `body`.
pub(super) struct Edge<'a> {
    pub from: usize,
    pub to: usize,
    pub body: usize,
    pub site: Node<'a>,
}

/// D-EVENT-CYCLE once for each cycle of events in `edges`, over the nodes
/// `keys`.
pub(super) fn report(
    ctx: &Context<'_, '_>,
    keys: &[Key<'_>],
    edges: &[Edge<'_>],
) -> Vec<Diagnostic> {
    let mut adj: Vec<Vec<usize>> = vec![Vec::new(); keys.len()];
    for (i, e) in edges.iter().enumerate() {
        adj[e.from].push(i);
    }
    let comp = components(&adj, edges);
    // Each set's first edge from a handler inside it, by where its site
    // stands.
    let mut first: Vec<Option<(usize, usize, usize)>> = vec![None; keys.len()];
    for (i, e) in edges.iter().enumerate() {
        if comp[e.from] != comp[e.to] || !matches!(keys[e.from], Key::Event(_)) {
            continue;
        }
        let at = (ctx.bodies[e.body].file, walk::start(e.site).unwrap_or(0), i);
        let slot = &mut first[comp[e.from]];
        if slot.is_none_or(|s| at < s) {
            *slot = Some(at);
        }
    }
    let mut out = Vec::new();
    for (_, _, i) in first.into_iter().flatten() {
        let e = &edges[i];
        let cycle = std::iter::once(i).chain(back_path(&adj, edges, &comp, e));
        let (event, steps) = steps(ctx, keys, edges, cycle);
        // The site's own step closes the cycle the message walks.
        let mut path: Vec<&String> = steps.iter().skip(1).collect();
        path.extend(steps.first());
        let path: Vec<&str> = path.into_iter().map(String::as_str).collect();
        out.push(ctx.bodies[e.body].at(
            Code::EventCycle,
            e.site,
            &[("event", event), ("path", &path.join(" → "))],
        ));
    }
    out
}

/// The steps of a cycle of `edges`, given from an edge out of an event:
/// each `on A emits B`, with ` via p` for the first callable (or default,
/// `via the default of R.a`) between, and
/// the event the first step emits.
fn steps<'a>(
    ctx: &Context<'_, '_>,
    keys: &[Key<'a>],
    edges: &[Edge<'_>],
    cycle: impl Iterator<Item = usize>,
) -> (&'a str, Vec<String>) {
    let (mut on, mut via, mut first) = ("", None, "");
    let mut out = Vec::new();
    for j in cycle {
        let e = &edges[j];
        if let Key::Event(a) = keys[e.from] {
            (on, via) = (a, None);
        }
        match keys[e.to] {
            Key::Callable(p) => {
                via = via.or_else(|| Some(p.to_owned()));
            }
            Key::Default(j) => {
                via = via.or_else(|| Some(ctx.bodies[j].label.clone()));
            }
            Key::Event(b) => {
                let via = via
                    .as_deref()
                    .map(|p| format!(" via {p}"))
                    .unwrap_or_default();
                out.push(format!("on {on} emits {b}{via}"));
                if first.is_empty() {
                    first = b;
                }
            }
        }
    }
    (first, out)
}

/// The shortest chain of edges from `e`'s target back to its source,
/// inside their set, each the first in source order where there is a
/// choice; empty when `e` is a loop on one event.
fn back_path(adj: &[Vec<usize>], edges: &[Edge<'_>], comp: &[usize], e: &Edge<'_>) -> Vec<usize> {
    let mut by: Vec<Option<usize>> = vec![None; adj.len()];
    let mut seen = vec![false; adj.len()];
    let mut queue = VecDeque::from([e.to]);
    seen[e.to] = true;
    while let Some(v) = queue.pop_front() {
        if v == e.from {
            break;
        }
        for &j in &adj[v] {
            let w = edges[j].to;
            if comp[w] == comp[v] && !std::mem::replace(&mut seen[w], true) {
                by[w] = Some(j);
                queue.push_back(w);
            }
        }
    }
    let mut out = Vec::new();
    let mut v = e.from;
    while v != e.to {
        let Some(j) = by[v] else { break };
        out.push(j);
        v = edges[j].from;
    }
    out.reverse();
    out
}

/// Each event's strongly connected set, by Tarjan's algorithm.
fn components(adj: &[Vec<usize>], edges: &[Edge<'_>]) -> Vec<usize> {
    const NONE: usize = usize::MAX;
    let n = adj.len();
    let (mut index, mut low, mut comp) = (vec![NONE; n], vec![0; n], vec![NONE; n]);
    let mut on = vec![false; n];
    let (mut stack, mut next, mut sets) = (Vec::new(), 0, 0);
    for root in 0..n {
        if index[root] != NONE {
            continue;
        }
        let mut call = vec![(root, 0)];
        index[root] = next;
        low[root] = next;
        next += 1;
        stack.push(root);
        on[root] = true;
        while let Some(top) = call.last_mut() {
            let v = top.0;
            if let Some(&j) = adj[v].get(top.1) {
                top.1 += 1;
                let w = edges[j].to;
                if index[w] == NONE {
                    index[w] = next;
                    low[w] = next;
                    next += 1;
                    stack.push(w);
                    on[w] = true;
                    call.push((w, 0));
                } else if on[w] {
                    low[v] = low[v].min(index[w]);
                }
                continue;
            }
            call.pop();
            if let Some(&(u, _)) = call.last() {
                low[u] = low[u].min(low[v]);
            }
            if low[v] == index[v] {
                while let Some(w) = stack.pop() {
                    on[w] = false;
                    comp[w] = sets;
                    if w == v {
                        break;
                    }
                }
                sets += 1;
            }
        }
    }
    comp
}
