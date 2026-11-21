//! Every slot's bound (flows.rs), the least that satisfies every value
//! given to it, a cycle that grows having none (rulings ▸
//! Hundred-twenty-fourth round 1).
//!
//! The slots are solved a strongly connected set at a time, each after
//! the sets it reads (Tarjan's order), so every value is bounded once,
//! with the set's own slots standing for themselves ([`Abs::own`]). A set
//! grows when some value holds one of its slots and more besides (`t =
//! "{t}x"`), or holds two of them while any text in the set is not empty
//! (`t = "{t}{t}"`); then each of its slots has no bound. Otherwise its
//! values are only copies of one another and of what comes from outside
//! it, so every slot in it is the longest of those. Linear in the values
//! and the slots, on stacks of its own, since a chain of parameters is as
//! long as the program.

use ldh_ir::ast;

use super::bounds::{Abs, UNBOUNDED, bound};
use super::flows::{Cand, Flows};
use super::slots::Slot;

/// Each slot's bound, by id.
pub(super) fn solve(p: &ast::Program, f: &mut Flows<'_>) -> Vec<u32> {
    let deps = edges(p, f);
    let n = f.cands.len();
    let mut value = vec![0u32; n];
    // The set being solved: each slot's place in it, while it is solved.
    let mut solving = vec![false; n];
    for set in components(&deps) {
        set.iter().for_each(|&s| solving[s as usize] = true);
        let ids = &f.ids;
        let known = |slot: Slot| ids.get(&slot).copied();
        let mut look = |slot: Slot| match known(slot) {
            Some(id) if solving[id as usize] => Abs::own(),
            Some(id) => Abs::known(value[id as usize]),
            None => Abs::ZERO,
        };
        let (mut longest, mut grows, mut doubles) = (0u32, false, false);
        for &s in &set {
            for cand in &f.cands[s as usize] {
                let abs = match *cand {
                    Cand::Expr(e, ctx) => bound(p, e, ctx, &mut look),
                    Cand::Slot(t) => look(t),
                };
                longest = longest.max(abs.at[0].unwrap_or(0));
                grows |= abs.at[1].is_some_and(|b| b > 0) || abs.at[2].is_some_and(|b| b > 0);
                doubles |= abs.at[2].is_some();
            }
        }
        let v = if grows || (doubles && longest > 0) {
            UNBOUNDED
        } else {
            longest
        };
        for &s in &set {
            solving[s as usize] = false;
            value[s as usize] = v;
        }
    }
    value
}

/// Each slot's id's dependencies: the slots its values read. Bounding a
/// value with every slot standing for itself names each one it reads;
/// a slot first seen here is given an id (and no value).
fn edges(p: &ast::Program, f: &mut Flows<'_>) -> Vec<Vec<u32>> {
    let mut deps: Vec<Vec<u32>> = Vec::new();
    let mut s = 0;
    while s < f.cands.len() {
        let mut read: Vec<Slot> = Vec::new();
        for cand in &f.cands[s] {
            let mut note = |slot: Slot| {
                read.push(slot);
                Abs::ZERO
            };
            match *cand {
                Cand::Expr(e, ctx) => {
                    bound(p, e, ctx, &mut note);
                }
                Cand::Slot(t) => {
                    note(t);
                }
            }
        }
        let ids: Vec<u32> = read.into_iter().map(|t| f.id(t)).collect();
        deps.push(ids);
        s += 1;
    }
    deps
}

/// The strongly connected sets of the graph `deps`, each after every set
/// it reaches: Tarjan's algorithm, kept on stacks of its own.
fn components(deps: &[Vec<u32>]) -> Vec<Vec<u32>> {
    const UNSEEN: u32 = u32::MAX;
    let n = deps.len();
    let mut index = vec![UNSEEN; n];
    let mut low = vec![0u32; n];
    let mut on_stack = vec![false; n];
    let mut stack: Vec<u32> = Vec::new();
    let mut out = Vec::new();
    let mut next = 0u32;
    for root in 0..n as u32 {
        if index[root as usize] != UNSEEN {
            continue;
        }
        // Each node entered, and how many of its edges are taken.
        let mut calls: Vec<(u32, usize)> = vec![(root, 0)];
        index[root as usize] = next;
        low[root as usize] = next;
        next += 1;
        stack.push(root);
        on_stack[root as usize] = true;
        while let Some(&mut (v, ref mut k)) = calls.last_mut() {
            let vi = v as usize;
            if let Some(&w) = deps[vi].get(*k) {
                *k += 1;
                let wi = w as usize;
                if index[wi] == UNSEEN {
                    index[wi] = next;
                    low[wi] = next;
                    next += 1;
                    stack.push(w);
                    on_stack[wi] = true;
                    calls.push((w, 0));
                } else if on_stack[wi] {
                    low[vi] = low[vi].min(index[wi]);
                }
                continue;
            }
            calls.pop();
            if let Some(&(u, _)) = calls.last() {
                low[u as usize] = low[u as usize].min(low[vi]);
            }
            if low[vi] == index[vi] {
                let mut set = Vec::new();
                while let Some(w) = stack.pop() {
                    on_stack[w as usize] = false;
                    set.push(w);
                    if w == v {
                        break;
                    }
                }
                out.push(set);
            }
        }
    }
    out
}
