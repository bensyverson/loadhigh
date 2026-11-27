//! A generic dataflow solver, forward or backward, to a fixpoint
//! (project/2026-11-27-typed-backend-design.md ▸ The end state, Step 3).
//!
//! The graph is nodes `0..n`; an analysis says what a node's input is,
//! given what reached it (`join`, which also holds a boundary: an entry, a
//! label something unseen reaches), and runs a node from its input
//! (`transfer`), sending a fact along each edge it leaves by. Sends name
//! their target, so one node may send several facts to one target (a
//! block with two jumps to one label) and an edge may carry its own fact.
//! The transfer is per node, not per instruction: the register tracker's
//! rewrites read several instructions at once and send at every jump
//! inside a run of instructions.
//!
//! Nodes are visited in `order` (reverse postorder forward, postorder
//! backward, from [`order`]) in sweeps until no node's input changes.
//! What has not reached a node yet does not count: a loop's head starts
//! from its ways in and is visited again once the way round has sent.
//! That optimism is sound only at the fixpoint, where every edge a node
//! is reached by has sent; [`solve`] returns nothing short of one.

use std::collections::BTreeSet;

/// Which way facts flow.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Direction {
    Forward,
    Backward,
}

/// A dataflow problem over nodes `0..n`.
pub trait Analysis {
    type Fact: Clone + PartialEq;
    /// Node `node`'s input, from the facts sent to it (in a fixed order):
    /// None while nothing reaches it. A node something outside the graph
    /// enters answers its boundary fact, whatever `from` holds.
    fn join(&self, node: usize, from: &[Self::Fact]) -> Option<Self::Fact>;
    /// Runs `node` from `input`, sending a fact to each node it reaches:
    /// a successor forward, a predecessor backward.
    fn transfer(&self, node: usize, input: &Self::Fact, send: &mut dyn FnMut(usize, Self::Fact));
}

/// The fixpoint: each node's input, and the facts sent to it, in the
/// order of their senders.
#[derive(Clone, Debug)]
pub struct Solution<F> {
    pub input: Vec<Option<F>>,
    pub from: Vec<Vec<F>>,
}

/// No fixpoint within [`SWEEPS`] sweeps. The caller falls back to an
/// answer without the loops.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct NoFixpoint;

/// How many sweeps [`solve`] makes before it gives up.
pub const SWEEPS: usize = 64;

/// Every node of the graph `succs` once: those `entries` reach in reverse
/// postorder forward, postorder backward, then the rest in index order.
pub fn order(succs: &[Vec<usize>], entries: &[usize], dir: Direction) -> Vec<usize> {
    let n = succs.len();
    let mut seen = vec![false; n];
    let mut post = Vec::with_capacity(n);
    for &root in entries {
        if root >= n || seen[root] {
            continue;
        }
        // An explicit stack of (node, next successor to try).
        seen[root] = true;
        let mut stack = vec![(root, 0)];
        while let Some((node, k)) = stack.last_mut() {
            if let Some(&s) = succs[*node].get(*k) {
                *k += 1;
                if s < n && !seen[s] {
                    seen[s] = true;
                    stack.push((s, 0));
                }
            } else {
                post.push(*node);
                stack.pop();
            }
        }
    }
    if dir == Direction::Forward {
        post.reverse();
    }
    post.extend((0..n).filter(|i| !seen[*i]));
    post
}

/// The analysis's fixpoint, visiting nodes in `order` (which names every
/// node once).
pub fn solve<A: Analysis>(a: &A, order: &[usize]) -> Result<Solution<A::Fact>, NoFixpoint> {
    let n = order.len();
    let mut pos = vec![0; n];
    for (k, node) in order.iter().enumerate() {
        pos[*node] = k;
    }
    let mut input: Vec<Option<A::Fact>> = vec![None; n];
    // What each node sent last, to whom, so a node's facts are replaced
    // when it runs again; and who sends to each node, by their place in
    // `order`.
    let mut sent: Vec<Vec<(usize, A::Fact)>> = vec![Vec::new(); n];
    let mut senders: Vec<BTreeSet<usize>> = vec![BTreeSet::new(); n];
    let mut ran = vec![false; n];
    let gather = |sent: &[Vec<(usize, A::Fact)>], senders: &BTreeSet<usize>, node: usize| {
        senders
            .iter()
            .flat_map(|k| sent[order[*k]].iter())
            .filter(|(to, _)| *to == node)
            .map(|(_, f)| f.clone())
            .collect::<Vec<_>>()
    };
    for _ in 0..SWEEPS {
        let mut changed = false;
        for &node in order {
            let from = gather(&sent, &senders[node], node);
            let now = a.join(node, &from);
            if ran[node] && now == input[node] {
                continue;
            }
            ran[node] = true;
            changed |= now != input[node];
            input[node] = now;
            let mut out = Vec::new();
            if let Some(fact) = &input[node] {
                a.transfer(node, fact, &mut |to, f| out.push((to, f)));
            }
            if out != sent[node] {
                changed = true;
                for (to, _) in &sent[node] {
                    senders[*to].remove(&pos[node]);
                }
                for (to, _) in &out {
                    senders[*to].insert(pos[node]);
                }
                sent[node] = out;
            }
        }
        if !changed {
            let from = (0..n)
                .map(|node| gather(&sent, &senders[node], node))
                .collect();
            return Ok(Solution { input, from });
        }
    }
    Err(NoFixpoint)
}
