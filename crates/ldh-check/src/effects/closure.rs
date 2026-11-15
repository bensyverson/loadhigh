//! The transitive closure of the effect facts over the call graph.
//!
//! The graph is meant to be acyclic (D-RECURSION), but a program with a
//! cycle still gets facts, and they must not depend on the order bodies are
//! visited in. So the closure runs over strongly connected components
//! (Tarjan's algorithm, iterative), callees first: a component without a
//! cycle is one body, closed over its callees; the members of a cycle
//! share the component's writes and reads, and take the safe side of the
//! rest, `Waits::Timed` and `complete: false` (facts.rs ▸ the contract).

use std::collections::{HashMap, HashSet};

use super::body::{Body, BodyKind};
use super::calls::{Callee, call_waits, callee_body};
use super::facts::{Effects, Target, Waits};
use super::local::Local;
use crate::program::NodeKey;

/// Every body's effects, and each call that closes a cycle in a
/// depth-first walk in body order (the caller and the callee), which
/// D-RECURSION reports.
pub(crate) fn close(
    bodies: &[Body<'_>],
    locals: &[Local<'_>],
    index: &HashMap<&str, usize>,
    external: &HashMap<&str, &Effects>,
) -> (Vec<Effects>, Vec<(usize, usize)>) {
    // Each call's callee body, when it is a declared callable or a
    // left-out default (starts.rs).
    let callees: Vec<Vec<Option<usize>>> = locals
        .iter()
        .map(|l| l.calls.iter().map(|c| callee_body(c, index)).collect())
        .collect();
    let edges: Vec<Vec<usize>> = callees
        .iter()
        .map(|cs| cs.iter().flatten().copied().collect())
        .collect();
    let (sccs, _) = tarjan(&edges);
    // D-RECURSION follows calls between callables alone: a cycle through
    // a default is default_cycles.rs's.
    let between: Vec<Vec<usize>> = locals
        .iter()
        .zip(&callees)
        .map(|(l, cs)| {
            l.calls
                .iter()
                .zip(cs)
                .filter(|(c, _)| matches!(c.callee, Callee::User(_)))
                .filter_map(|(_, j)| *j)
                .collect()
        })
        .collect();
    let (_, cycles) = tarjan(&between);
    let mut comp = vec![0; bodies.len()];
    for (k, scc) in sccs.iter().enumerate() {
        for &m in scc {
            comp[m] = k;
        }
    }
    let g = Graph {
        bodies,
        locals,
        callees: &callees,
        comp: &comp,
        external,
    };
    let run = run_defaults(bodies, &edges);
    let mut done: Vec<Option<Effects>> = vec![None; bodies.len()];
    for scc in &sccs {
        if scc.iter().all(|&m| !run[m]) {
            for &m in scc {
                done[m] = Some(Effects::default());
            }
            continue;
        }
        let cyclic = scc.len() > 1 || edges[scc[0]].contains(&scc[0]);
        if cyclic {
            close_cycle(&g, scc, &mut done);
        } else {
            let i = scc[0];
            done[i] = Some(close_one(&g, i, &done, None));
        }
    }
    let effects = done
        .into_iter()
        .map(|e| e.expect("every body is in a component"))
        .collect();
    (effects, cycles)
}

/// Which bodies are closed: every body but a default, and each default a
/// closed body runs, at any depth. A default no body runs has no reader of
/// its facts (they reach the facts only through a body that runs it), and
/// closing every default of a long chain of records copied each one's
/// transitive reads, quadratic (rv111_probes.rs ▸
/// prerelease_rv111_f2_a_chain_of_defaults_is_linear).
fn run_defaults(bodies: &[Body<'_>], edges: &[Vec<usize>]) -> Vec<bool> {
    let mut run: Vec<bool> = bodies.iter().map(|b| b.kind != BodyKind::Default).collect();
    let mut stack: Vec<usize> = (0..bodies.len()).filter(|&i| run[i]).collect();
    while let Some(i) = stack.pop() {
        for &j in &edges[i] {
            if !run[j] {
                run[j] = true;
                stack.push(j);
            }
        }
    }
    run
}

/// The strongly connected components, each finished before any component
/// that reaches it, and the calls that close a cycle on the walk's path.
fn tarjan(edges: &[Vec<usize>]) -> (Vec<Vec<usize>>, Vec<(usize, usize)>) {
    let n = edges.len();
    let mut t = Tarjan {
        order: vec![None; n],
        low: vec![0; n],
        on_stack: vec![false; n],
        on_path: vec![false; n],
        stack: Vec::new(),
        work: Vec::new(),
        next: 0,
    };
    let mut sccs = Vec::new();
    let mut cycles = Vec::new();
    for root in 0..n {
        if t.order[root].is_some() {
            continue;
        }
        t.enter(root);
        while let Some(&(v, e)) = t.work.last() {
            if let Some(&w) = edges[v].get(e) {
                t.work.last_mut().expect("the current body").1 += 1;
                match t.order[w] {
                    None => t.enter(w),
                    Some(ow) if t.on_stack[w] => {
                        t.low[v] = t.low[v].min(ow);
                        if t.on_path[w] {
                            cycles.push((v, w));
                        }
                    }
                    Some(_) => {}
                }
                continue;
            }
            t.work.pop();
            t.on_path[v] = false;
            if let Some(&(parent, _)) = t.work.last() {
                t.low[parent] = t.low[parent].min(t.low[v]);
            }
            if Some(t.low[v]) == t.order[v] {
                let mut scc = Vec::new();
                while let Some(w) = t.stack.pop() {
                    t.on_stack[w] = false;
                    scc.push(w);
                    if w == v {
                        break;
                    }
                }
                scc.sort_unstable();
                sccs.push(scc);
            }
        }
    }
    (sccs, cycles)
}

/// Tarjan's walk state: each body's visit order and low link, the
/// component stack, and the walk's own stack of (body, next edge).
struct Tarjan {
    order: Vec<Option<usize>>,
    low: Vec<usize>,
    on_stack: Vec<bool>,
    on_path: Vec<bool>,
    stack: Vec<usize>,
    work: Vec<(usize, usize)>,
    next: usize,
}

impl Tarjan {
    fn enter(&mut self, v: usize) {
        self.order[v] = Some(self.next);
        self.low[v] = self.next;
        self.next += 1;
        self.stack.push(v);
        self.on_stack[v] = true;
        self.on_path[v] = true;
        self.work.push((v, 0));
    }
}

/// What a body's callees inside its own cycle give it: the cycle's writes
/// and reads, with no node of their own.
struct Cycle {
    /// The cycle's component, by its number in `comp`.
    id: usize,
    writes: Vec<Target>,
    reads: Vec<Target>,
}

/// The closure's inputs: each body's callee per call (None for a call of
/// anything but a declared callable) and each body's component.
pub(crate) struct Graph<'g, 'c, 'a> {
    pub bodies: &'g [Body<'a>],
    pub locals: &'g [Local<'c>],
    pub callees: &'g [Vec<Option<usize>>],
    pub comp: &'g [usize],
    /// The std modules' callables, closed: by qualified name.
    pub external: &'g HashMap<&'g str, &'g Effects>,
}

/// Collects targets in first-seen order, de-duplicated through a set, so
/// a long chain of callees costs time linear in what it copies.
struct Targets<T> {
    list: Vec<T>,
    seen: HashSet<Target>,
}

impl<T> Targets<T> {
    fn new(list: Vec<T>, of: impl Fn(&T) -> &Target) -> Self {
        let seen = list.iter().map(|x| of(x).clone()).collect();
        Targets { list, seen }
    }

    /// Adds `t` (as `x`) unless it is a parameter or already present.
    fn add(&mut self, t: &Target, x: impl FnOnce() -> T) {
        if !matches!(t, Target::Param(_)) && !self.seen.contains(t) {
            self.seen.insert(t.clone());
            self.list.push(x());
        }
    }
}

/// One body's effects: its own, then each call's callee's, in call order.
fn close_one(
    g: &Graph<'_, '_, '_>,
    i: usize,
    done: &[Option<Effects>],
    cycle: Option<&Cycle>,
) -> Effects {
    let body = &g.bodies[i];
    let local = &g.locals[i];
    let key = |n| NodeKey::of(body.file, n);
    let mut writes = Targets::new(
        local
            .writes
            .iter()
            .map(|(t, n)| (t.clone(), key(*n)))
            .collect(),
        |(t, _)| t,
    );
    let mut reads = Targets::new(local.reads.clone(), |t| t);
    let mut waits = local
        .waits
        .iter()
        .map(|w| w.waits)
        .max()
        .unwrap_or_default();
    let mut complete = local.complete;
    for (call, callee) in local.calls.iter().zip(&g.callees[i]) {
        let at = key(call.node);
        let closed = match *callee {
            Some(j) => match cycle {
                Some(c) if g.comp[j] == c.id => {
                    for t in &c.writes {
                        writes.add(t, || (t.clone(), at));
                    }
                    for t in &c.reads {
                        reads.add(t, || t.clone());
                    }
                    continue;
                }
                _ => Some(done[j].as_ref().expect("a callee closes first")),
            },
            // A std module's callable: its facts, closed in its own module.
            None if matches!(call.callee, Callee::User(_)) => g.external.get(call.name).copied(),
            None => None,
        };
        let Some(e) = closed else {
            waits = waits.max(call_waits(call, None));
            continue;
        };
        waits = waits.max(call_waits(call, Some(e.waits)));
        complete &= e.complete;
        for (t, _) in &e.writes {
            writes.add(t, || (t.clone(), at));
        }
        for t in &e.reads {
            reads.add(t, || t.clone());
        }
    }
    if body.timed_trigger {
        waits = Waits::Timed;
    }
    Effects {
        writes: writes.list,
        reads: reads.list,
        waits,
        complete,
        param_writes: param_writes(g, i, done),
    }
}

/// Body `i`'s writes through its own `inout` parameters (facts.rs ▸
/// Effects::param_writes): its own, and each forwarded to a parameter its
/// callee writes through, or to a callee whose facts are unknown. A
/// callee in the body's own cycle is left to [`close_cycle`]'s fixed
/// point.
fn param_writes(g: &Graph<'_, '_, '_>, i: usize, done: &[Option<Effects>]) -> Vec<String> {
    let local = &g.locals[i];
    let mut out = local.param_writes.clone();
    for f in &local.forwards {
        let call = &local.calls[f.call];
        let closed = match g.callees[i][f.call] {
            Some(j) if g.comp[j] == g.comp[i] => continue,
            Some(j) => done[j].as_ref(),
            None => g.external.get(call.name).copied(),
        };
        let written = closed.is_none_or(|e| e.param_writes.iter().any(|p| p == f.param));
        if written && !out.contains(&f.own) {
            out.push(f.own.clone());
        }
    }
    out
}

/// The members of a cycle: each its own effects and the cycle's, waits
/// Timed and the facts incomplete, the same whichever member is reached
/// first.
fn close_cycle(g: &Graph<'_, '_, '_>, members: &[usize], done: &mut [Option<Effects>]) {
    let id = g.comp[members[0]];
    let none = Cycle {
        id,
        writes: Vec::new(),
        reads: Vec::new(),
    };
    // Each member alone, its calls into the cycle left out, gives the
    // cycle's union.
    let mut writes = Targets::new(Vec::new(), |t| t);
    let mut reads = Targets::new(Vec::new(), |t| t);
    for &m in members {
        let e = close_one(g, m, done, Some(&none));
        for (t, _) in &e.writes {
            writes.add(t, || t.clone());
        }
        for t in &e.reads {
            reads.add(t, || t.clone());
        }
    }
    let cycle = Cycle {
        id,
        writes: writes.list,
        reads: reads.list,
    };
    for &m in members {
        let mut e = close_one(g, m, done, Some(&cycle));
        e.waits = Waits::Timed;
        e.complete = false;
        done[m] = Some(e);
    }
    // A write through a parameter forwarded around the cycle: grows until
    // no member gains one, each pass adding at least one of the members'
    // finitely many parameters.
    let mut grew = true;
    while grew {
        grew = false;
        for &m in members {
            for f in &g.locals[m].forwards {
                let Some(j) = g.callees[m][f.call].filter(|&j| g.comp[j] == id) else {
                    continue;
                };
                let written = done[j]
                    .as_ref()
                    .is_some_and(|e| e.param_writes.iter().any(|p| p == f.param));
                let e = done[m].as_mut().expect("a member closed above");
                if written && !e.param_writes.contains(&f.own) {
                    e.param_writes.push(f.own.clone());
                    grew = true;
                }
            }
        }
    }
}
