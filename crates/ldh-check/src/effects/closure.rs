//! The transitive closure of the effect facts over the call graph.
//!
//! The graph is meant to be acyclic (D-RECURSION), but a program with a
//! cycle still gets facts, and they must not depend on the order bodies are
//! visited in. So the closure runs over strongly connected components
//! (Tarjan's algorithm, iterative), callees first: a component without a
//! cycle is one body, closed over its callees; the members of a cycle
//! share the component's writes and reads, and take the safe side of the
//! rest, `Waits::Timed` and `complete: false` (facts.rs ▸ the contract).

use std::collections::HashMap;

use ldh_syntax::NodeKind;

use super::body::{Body, BodyKind};
use super::calls::{Callee, call_waits, callee_body};
use super::closed::{Closed, Part};
use super::facts::{Effects, Target, Waits};
use super::local::Local;
use crate::program::NodeKey;
use crate::symbols::Def;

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
/// prerelease_timing_rv111_f2_a_chain_of_defaults_is_linear).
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
/// and reads (closed.rs ▸ the sets' rules place them at the call).
struct Cycle {
    /// The cycle's component, by its number in `comp`.
    id: usize,
    /// None while each member is closed alone, its calls into the cycle
    /// left out.
    set: Option<Closed>,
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

/// One body's effects: its own, then each call's callee's, in call order,
/// each callee's closed set shared rather than copied (closed.rs), so a
/// long chain of callees costs time linear in its length.
fn close_one(
    g: &Graph<'_, '_, '_>,
    i: usize,
    done: &[Option<Effects>],
    cycle: Option<&Cycle>,
) -> Effects {
    let body = &g.bodies[i];
    let local = &g.locals[i];
    let key = |n| NodeKey::of(body.file, n);
    let writes = local
        .writes
        .iter()
        .map(|(t, n)| (t.clone(), key(*n)))
        .collect();
    let mut parts = Vec::new();
    let mut second = Second::new(g, i);
    let mut waits = local
        .waits
        .iter()
        .map(|w| w.waits)
        .max()
        .unwrap_or_default();
    // A variable-font `text`'s wait is refused where it stands, so it is
    // not reported again as its callers' own (review rv233 F3).
    let mut waits_by_text = local
        .waits
        .iter()
        .all(|w| w.node.kind() == NodeKind::TextStmt);
    let mut complete = local.complete;
    for (k, (call, callee)) in local.calls.iter().zip(&g.callees[i]).enumerate() {
        let at = key(call.node);
        let closed = match *callee {
            Some(j) => match cycle {
                Some(c) if g.comp[j] == c.id => {
                    if let Some(set) = &c.set {
                        parts.push(Part {
                            at,
                            set: set.clone(),
                        });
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
            let added = call_waits(call, None);
            waits = waits.max(added);
            waits_by_text &= added == Waits::Never;
            continue;
        };
        let added = call_waits(call, Some(e.waits));
        waits = waits.max(added);
        // Only a `fn`'s or a `proc`'s variable-font `text` is refused where
        // it stands (D-VARIABLE-FONT-NO-WAIT); a `task`'s is legal, so its
        // wait is the caller's own and stays reported. A default's waits
        // are its callees' (facts.rs ▸ `waits_by_text`, "its own or reached
        // through a call"), so it carries the fault as a fn or proc does
        // (review rv237 F4).
        let text_fault = e.waits_by_text
            && matches!(
                call.callee,
                Callee::User(Def::Fn | Def::Proc) | Callee::Default(_)
            );
        waits_by_text &= added == Waits::Never || text_fault;
        complete &= e.complete;
        parts.push(Part {
            at,
            set: e.closed.clone(),
        });
        second.call(k, at, e);
    }
    if body.timed_trigger {
        waits = Waits::Timed;
        waits_by_text = false;
    }
    let closed = Closed::new(writes, local.reads.clone(), parts);
    let (foreign, through) = second.close();
    Effects {
        closed,
        foreign,
        through,
        waits,
        waits_by_text,
        complete,
        param_writes: param_writes(g, i, done),
    }
}

/// One body's second fact set and its accesses through each actor or pool
/// parameter (facts.rs ▸ Effects::foreign), gathered call by call: a
/// callee's second set is the caller's, and its accesses through a
/// parameter are the caller's through the argument it binds, through the
/// caller's own parameter when the argument names one of its actors, else
/// in the caller's second set (question 272 (2)).
struct Second<'g, 'c> {
    local: &'g Local<'c>,
    file: usize,
    /// The callees' second sets, and their sets through the parameters
    /// the body binds to actors not of its own parameters.
    foreign: Vec<Part>,
    /// Each of the body's parameters' callees' sets, in the order first
    /// met.
    through: Vec<(&'c str, Vec<Part>)>,
    /// The body's actor or pool arguments by call, so a body of many calls
    /// costs time linear in them.
    args_of: HashMap<usize, Vec<usize>>,
}

impl<'g, 'c> Second<'g, 'c> {
    fn new(g: &'g Graph<'_, 'c, '_>, i: usize) -> Self {
        let local = &g.locals[i];
        let mut args_of: HashMap<usize, Vec<usize>> = HashMap::new();
        for (n, a) in local.actor_args.iter().enumerate() {
            args_of.entry(a.call).or_default().push(n);
        }
        Second {
            local,
            args_of,
            file: g.bodies[i].file,
            foreign: Vec::new(),
            // Each parameter the body's own accesses go through first.
            through: local
                .through
                .iter()
                .map(|t| (t.param, Vec::new()))
                .collect(),
        }
    }

    /// The call at index `k` of the body's calls, at node `at`, whose
    /// callee's facts are `e`.
    fn call(&mut self, k: usize, at: NodeKey, e: &Effects) {
        self.foreign.push(Part {
            at,
            set: e.foreign.clone(),
        });
        let local = self.local;
        let args = self.args_of.remove(&k).unwrap_or_default();
        for a in args.into_iter().map(|n| &local.actor_args[n]) {
            let Some(set) = e.through_set(a.param) else {
                continue;
            };
            let part = Part {
                at,
                set: set.clone(),
            };
            match a.via {
                None => self.foreign.push(part),
                Some(own) => self.parts_of(own).push(part),
            }
        }
    }

    fn parts_of(&mut self, param: &'c str) -> &mut Vec<Part> {
        let i = match self.through.iter().position(|(p, _)| *p == param) {
            Some(i) => i,
            None => {
                self.through.push((param, Vec::new()));
                self.through.len() - 1
            }
        };
        &mut self.through[i].1
    }

    /// The second set, and the set through each parameter some access is
    /// made through.
    fn close(mut self) -> (Closed, Vec<(String, Closed)>) {
        let file = self.file;
        let writes = |ws: &[(Target, ldh_syntax::ast::Node<'_>)]| {
            ws.iter()
                .map(|(t, n)| (t.clone(), NodeKey::of(file, *n)))
                .collect::<Vec<_>>()
        };
        let foreign = Closed::new(
            writes(&self.local.foreign_writes),
            self.local.foreign_reads.clone(),
            std::mem::take(&mut self.foreign),
        );
        let through = self
            .through
            .into_iter()
            .map(|(p, parts)| {
                let own = self.local.through.iter().find(|t| t.param == p);
                let set = Closed::new(
                    own.map_or_else(Vec::new, |t| writes(&t.writes)),
                    own.map_or_else(Vec::new, |t| t.reads.clone()),
                    parts,
                );
                (p.to_owned(), set)
            })
            .collect();
        (foreign, through)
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
    // Each member alone, its calls into the cycle left out, gives the
    // cycle's union.
    let alone = Cycle { id, set: None };
    let parts = members
        .iter()
        .map(|&m| Part {
            at: g.bodies[m].key,
            set: close_one(g, m, done, Some(&alone)).closed,
        })
        .collect();
    let cycle = Cycle {
        id,
        set: Some(Closed::new(Vec::new(), Vec::new(), parts)),
    };
    for &m in members {
        let mut e = close_one(g, m, done, Some(&cycle));
        e.waits = Waits::Timed;
        e.waits_by_text = false;
        e.complete = false;
        // The safe side of the second set: every access the cycle makes.
        e.foreign = e.closed.clone();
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
