//! D-DEFAULT-SPAWNS-OWN-KIND (rulings ▸ Hundred-seventh round 4; review
//! rv109 F3): a kind's field defaults run at the spawn that makes the
//! actor, which then holds its slot but is not yet in its pool's spawn
//! order (04 §3), so a default may not spawn another actor of its own
//! kind. A full one-slot `recycle` pool had no member to replace there,
//! and the program sat on a cycle through the kind's default that no
//! other rule reports (a spawn runs the defaults it leaves out,
//! starts.rs), whose waits fact the lowering could not match (leaf
//! `i1OUnK`).
//!
//! Every spawn of the kind counts, whatever its pool: a declared pool,
//! `recycle` or fixed, a pool parameter, or no pool (a single kind's one
//! slot, which the half-made actor holds); and every way a default runs
//! code counts: a proc call, a record's or a call's left-out default, and
//! another kind's spawn that leaves out a default of its own, through any
//! depth. A spawn cannot be written in a default itself (`spawn` is a
//! statement or a `let`'s value), so the report stands at the call,
//! construction or spawn in the default that leads to one, naming the
//! callable whose body spawns. A std member's body is not the program's,
//! and it cannot name the program's kinds.
//!
//! The kinds each body can spawn, its callees' included, close over the
//! call graph's components, callees first: linear in the bodies and
//! calls, times the number of kinds with a field default over 64.

use std::collections::{HashMap, HashSet, VecDeque};

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::NodeKind;
use ldh_syntax::ast::Node;

use super::body::{Body, BodyKind};
use super::callables::{Context, head};
use super::calls::Callee;
use super::walk::preorder;
use crate::components::components;

/// A set of kinds, one bit each, by their index among the kinds with a
/// field default.
type Kinds = Vec<u64>;

fn has(set: &Kinds, k: usize) -> bool {
    set[k / 64] & (1 << (k % 64)) != 0
}

/// Every D-DEFAULT-SPAWNS-OWN-KIND of the program.
pub(super) fn check(ctx: &Context<'_, '_>) -> Vec<Diagnostic> {
    let bodies = ctx.bodies;
    let mut kinds: HashMap<&str, usize> = HashMap::new();
    for b in bodies.iter().filter(|b| b.kind == BodyKind::Default) {
        if let Some(a) = b.actor {
            let next = kinds.len();
            kinds.entry(a).or_insert(next);
        }
    }
    if kinds.is_empty() {
        return Vec::new();
    }
    let edges: Vec<Vec<usize>> = ctx
        .locals
        .iter()
        .map(|l| {
            l.calls
                .iter()
                .filter(|c| c.callee != Callee::Ring)
                .filter_map(|c| ctx.callee_body(c))
                .collect()
        })
        .collect();
    let reached = reached_from_defaults(bodies, &edges);
    let own: Vec<Vec<(usize, Node<'_>)>> = bodies
        .iter()
        .enumerate()
        .map(|(i, b)| {
            if reached[i] {
                spawns(b, &kinds)
            } else {
                Vec::new()
            }
        })
        .collect();
    let sets = closed_sets(&edges, &own, kinds.len());

    let mut out = Vec::new();
    for (j, b) in bodies.iter().enumerate() {
        let (BodyKind::Default, Some(kind)) = (b.kind, b.actor) else {
            continue;
        };
        let k = kinds[kind];
        if !has(&sets[j], k) {
            continue;
        }
        let first = ctx.locals[j]
            .calls
            .iter()
            .filter(|c| c.callee != Callee::Ring)
            .find_map(|c| {
                let callee = ctx.callee_body(c)?;
                has(&sets[callee], k).then_some((c, callee))
            });
        let Some((call, callee)) = first else {
            continue;
        };
        let Some((holder, spawn)) = spawner(&edges, &own, &sets, callee, k) else {
            continue;
        };
        let h = &bodies[holder];
        let line = h.line(spawn.range().0).to_string();
        // starts.rs labels an actor's field default `the default of K.f`.
        let field = b.label.strip_prefix("the default of ").unwrap_or(&b.label);
        out.push(b.at(
            Code::DefaultSpawnsOwnKind,
            call.node,
            &[
                ("field", field),
                ("call", &head(call.node.text())),
                ("kind", kind),
                ("line", &line),
                ("proc", &h.label),
            ],
        ));
    }
    out
}

/// Which bodies an actor's field default can run, its own included.
fn reached_from_defaults(bodies: &[Body<'_>], edges: &[Vec<usize>]) -> Vec<bool> {
    let mut reached = vec![false; bodies.len()];
    let mut stack: Vec<usize> = bodies
        .iter()
        .enumerate()
        .filter(|(_, b)| b.kind == BodyKind::Default && b.actor.is_some())
        .map(|(i, _)| i)
        .collect();
    while let Some(v) = stack.pop() {
        if std::mem::replace(&mut reached[v], true) {
            continue;
        }
        stack.extend(edges[v].iter().copied().filter(|&w| !reached[w]));
    }
    reached
}

/// Each spawn written in body `b` of a kind in `kinds`, with its kind's
/// index, in source order.
fn spawns<'a>(b: &Body<'a>, kinds: &HashMap<&str, usize>) -> Vec<(usize, Node<'a>)> {
    let roots = b
        .stmts
        .iter()
        .map(|s| s.syntax())
        .chain(b.conds.iter().copied());
    roots
        .flat_map(|r| preorder(r, |_| true))
        .filter(|n| matches!(n.kind(), NodeKind::SpawnStmt | NodeKind::SpawnExpr))
        .filter_map(|n| {
            let kind = n.words().nth(1)?.text;
            Some((*kinds.get(kind)?, n))
        })
        .collect()
}

/// The kinds each body spawns, its callees' included: the members of a
/// cycle share theirs.
fn closed_sets(edges: &[Vec<usize>], own: &[Vec<(usize, Node<'_>)>], kinds: usize) -> Vec<Kinds> {
    let words = kinds.div_ceil(64);
    let mut sets = vec![vec![0u64; words]; edges.len()];
    // Callees come first; a member of the same component is still empty
    // when it is read, and takes the whole component's set after.
    for comp in components(edges) {
        let mut set = vec![0u64; words];
        for &v in &comp {
            for &(k, _) in &own[v] {
                set[k / 64] |= 1 << (k % 64);
            }
            for &w in &edges[v] {
                for (s, t) in set.iter_mut().zip(&sets[w]) {
                    *s |= t;
                }
            }
        }
        for &v in &comp {
            sets[v].clone_from(&set);
        }
    }
    sets
}

/// The first body, from `start` down the calls whose callees spawn kind
/// `k`, that spawns it itself, and its spawn: breadth first, so a cycle
/// whose members share the set is left by the first member that spawns.
fn spawner<'a>(
    edges: &[Vec<usize>],
    own: &[Vec<(usize, Node<'a>)>],
    sets: &[Kinds],
    start: usize,
    k: usize,
) -> Option<(usize, Node<'a>)> {
    let mut seen = HashSet::from([start]);
    let mut queue = VecDeque::from([start]);
    while let Some(v) = queue.pop_front() {
        if let Some(&(_, n)) = own[v].iter().find(|(kk, _)| *kk == k) {
            return Some((v, n));
        }
        for &w in &edges[v] {
            if has(&sets[w], k) && seen.insert(w) {
                queue.push_back(w);
            }
        }
    }
    None
}
