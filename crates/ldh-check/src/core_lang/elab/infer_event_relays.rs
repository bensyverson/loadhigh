//! The relays among event payloads (04:30; design part 12 ▸ Inference that
//! stays, Revision 18 and this leaf's revision), read from the program
//! before the inference runs: what each `emit` in a handler reads of the
//! handler's binders, followed through locals and `if`s
//! (infer_event_flow.rs; review rv51 F1 to F3).
//!
//! A plain relay, `on A(a) { emit B(a) }` or `let t = a; emit B(t)`,
//! passes its binder through, so B takes A's type. Plain relays that close
//! a cycle make the cycle's values one type with no `emit` in it to type
//! them: each relay's binder types the next relay's `emit`, around and
//! back, so "the earliest `emit` that passes a typed value" names the
//! cycle itself. Typed by replacing each relay's record in turn, a cycle
//! fed from outside by two types (or by literals of two sizes) rotated
//! them forever (review rv50 F5). So the values a cycle of plain relays
//! joins are one class (infer_event_classes.rs): its relays type nothing,
//! and the class takes the earliest typed `emit` into any of its values
//! from outside it, or, with none, the smallest type holding every literal
//! passed to any of them. That is a fixed point of 04:30's rule, and the
//! one Revision 40's note allows: every relay in the cycle carries the
//! class's type, and a disagreeing typed `emit` is the D-EMIT-MISMATCH, at
//! itself, the later one. A cycle through relays that are not plain
//! (`min(a, a)`) is joined the same way once the worklist finds it
//! re-typing its values (infer_events.rs ▸ the backstop): the relays here
//! give the graph of every relay, whose cycles bound what may be joined.
//!
//! A relay that builds a value from its own binder, `on A(a) { emit
//! A([a, a]) }`, has no fixed point (rulings ▸ Sixty-fifth round 2): its
//! value holds the binder's type strictly inside it, and plain relays carry
//! it back into that binder. That is seen at the `emit`, whatever the
//! source order and however many `emit`s the program holds (review rv50 F1,
//! F3), and the event is D-ANNOTATION-NEEDED (infer_events_untyped.rs).
//! Whether plain relays carry a value back is read once per `emit` before
//! the worklist, each search confined to the values that can close a cycle
//! with that `emit` (review rv51 F6: a search of the whole graph per
//! building `emit` cost n·n).

use std::collections::{HashMap, HashSet, VecDeque};

use super::super::resolve::Slot;
use super::super::stmt::{Block, ItemBody, Program, StmtKind};
use super::Names;
use super::infer_event_classes::{Classes, Pos};
use super::infer_event_flow::{Flow, Flows};
use super::infer_event_types::Rank;
use super::walk::{Seen, walk};

/// What one value of an `emit` in a handler reads of the handler's
/// binders.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(super) enum Reads {
    /// None of them.
    #[default]
    Free,
    /// One or more, not passed through as one.
    Binder,
    /// The binder at this position, passed through unchanged or kept in
    /// its type by operations with literals (`a + 0`): a plain relay.
    Bare(usize),
}

/// An `emit` in a handler that binds an event.
pub(super) struct Site {
    pub bound: String,
    pub event: String,
    pub args: Vec<Reads>,
    /// Per value, the binder positions it reads.
    pub touched: Vec<Vec<usize>>,
    /// Per value, the binder positions it reads that plain relays carry
    /// the value back into.
    pub back: Vec<Vec<usize>>,
}

/// The program's relays, and the classes its cycles make.
#[derive(Default)]
pub(super) struct Relays {
    /// By `emit`, those in a handler that binds an event.
    pub sites: HashMap<Rank, Site>,
    /// Per event, the event each `emit` of it relays from: the event its
    /// handler binds, when the `emit` reads a binder of it; None for any
    /// other `emit` (infer_events_untyped.rs).
    pub emitted_in: HashMap<String, Vec<Option<String>>>,
    /// The plain relays, by the value they pass on.
    next: HashMap<Pos, Vec<Pos>>,
    /// Every relay, plain or not, as edges from a binder's value.
    every: HashMap<Pos, Vec<Pos>>,
    /// Per value, its strongly connected component in `every`.
    loops: HashMap<Pos, usize>,
    /// Per value, the relays into it, by rank.
    into: HashMap<Pos, Vec<Rank>>,
    pub classes: Classes,
}

impl Relays {
    /// Reads `core`'s `emit`s, resolving names through `names`.
    pub(super) fn of(core: &Program<'_>, names: &Names) -> Relays {
        let mut r = Relays::default();
        for (fi, items) in core.files.iter().enumerate() {
            let file = fi as u32;
            for item in items {
                let start = item.origin.span.start;
                match &item.body {
                    ItemBody::Callable { body: Some(b), .. } | ItemBody::Test { script: b, .. } => {
                        r.body(file, b, None);
                    }
                    ItemBody::Owner {
                        handlers, script, ..
                    } => {
                        for h in handlers {
                            let Some(b) = &h.body else { continue };
                            let bound = super::infer_event_units::bound_event(h).map(|e| {
                                let slots: Vec<Option<Slot>> = h
                                    .trigger
                                    .into_iter()
                                    .flat_map(|t| t.words().skip(2))
                                    .map(|w| {
                                        let (s, t) = (w.token.start as u32, w.token.end() as u32);
                                        names.binders.get(&(file, s, t)).copied()
                                    })
                                    .collect();
                                (e, Flows::of(b, slots, (file, start), names))
                            });
                            r.body(file, b, bound);
                        }
                        r.body(file, script, None);
                    }
                    _ => {}
                }
            }
        }
        r.classify();
        r.loops = loops(&r.every);
        r.backs();
        let mut ranks: Vec<Rank> = r.sites.keys().copied().collect();
        ranks.sort_unstable();
        for rank in ranks {
            let s = &r.sites[&rank];
            for (j, t) in s.touched.iter().enumerate() {
                if !t.is_empty() {
                    r.into.entry((s.event.clone(), j)).or_default().push(rank);
                }
            }
        }
        r
    }

    /// Notes the `emit`s of block `b`, in a handler binding `bound` (its
    /// event and its locals' readings) or in another body.
    fn body(&mut self, file: u32, b: &Block<'_>, bound: Option<(String, Flows<'_>)>) {
        walk(b, false, |s| {
            let Seen::Stmt(s) = s else { return };
            let StmtKind::Emit {
                event: Some(e),
                args,
            } = &s.kind
            else {
                return;
            };
            let Some((a, flows)) = &bound else {
                self.emitted_in
                    .entry(e.text.to_owned())
                    .or_default()
                    .push(None);
                return;
            };
            let flows: Vec<Flow> = args
                .iter()
                .map(|arg| {
                    super::call_args::written_value(arg).map_or(Flow::Free, |v| flows.value(v))
                })
                .collect();
            let mut reads = Vec::new();
            let mut touched = Vec::new();
            for (j, f) in flows.into_iter().enumerate() {
                let to = (e.text.to_owned(), j);
                if let Flow::Bare(i) = f {
                    self.next
                        .entry((a.clone(), i))
                        .or_default()
                        .push(to.clone());
                }
                let t = f.touched();
                for &k in &t {
                    self.every
                        .entry((a.clone(), k))
                        .or_default()
                        .push(to.clone());
                }
                reads.push(match f {
                    Flow::Free => Reads::Free,
                    Flow::Bare(i) => Reads::Bare(i),
                    Flow::Binder(_) => Reads::Binder,
                });
                touched.push(t);
            }
            let relays = reads.iter().any(|r| *r != Reads::Free);
            self.emitted_in
                .entry(e.text.to_owned())
                .or_default()
                .push(relays.then(|| a.clone()));
            let back = vec![Vec::new(); reads.len()];
            self.sites.insert(
                (file, s.origin.span.start),
                Site {
                    bound: a.clone(),
                    event: e.text.to_owned(),
                    args: reads,
                    touched,
                    back,
                },
            );
        });
    }

    /// The classes: each cycle of plain relays (a strongly connected
    /// component of more than one value, or one that relays to itself).
    fn classify(&mut self) {
        let (nodes, adj) = graph(&self.next);
        for comp in components(&adj) {
            let cyclic = comp.len() > 1 || adj[comp[0]].contains(&comp[0]);
            if cyclic {
                self.classes
                    .add(comp.iter().map(|&n| nodes[n].clone()).collect());
            }
        }
    }

    /// Each site's `back`: the binders each value reads that plain relays
    /// carry the value back into. A path back from `to` into binder `u`
    /// stays inside the cycle the relay `u → to` closes in `every`, so each
    /// search is confined to that component, and one search from each value
    /// is shared by every `emit` into it.
    fn backs(&mut self) {
        let mut memo: HashMap<Pos, HashSet<Pos>> = HashMap::new();
        let mut ranks: Vec<Rank> = self.sites.keys().copied().collect();
        ranks.sort_unstable();
        for rank in ranks {
            let s = &self.sites[&rank];
            let mut back = vec![Vec::new(); s.args.len()];
            for (j, t) in s.touched.iter().enumerate() {
                if s.args[j] != Reads::Binder {
                    continue;
                }
                let to: Pos = (s.event.clone(), j);
                for &k in t {
                    let u: Pos = (s.bound.clone(), k);
                    let Some(c) = self.loops.get(&u).copied() else {
                        continue;
                    };
                    if self.loops.get(&to) != Some(&c) {
                        continue;
                    }
                    let reach = memo
                        .entry(to.clone())
                        .or_insert_with(|| self.reach_within(&to, c));
                    if to == u || reach.contains(&u) {
                        back[j].push(k);
                    }
                }
            }
            if let Some(s) = self.sites.get_mut(&rank) {
                s.back = back;
            }
        }
    }

    /// The values plain relays carry `from` into, inside component `c` of
    /// `every`.
    fn reach_within(&self, from: &Pos, c: usize) -> HashSet<Pos> {
        let mut seen: HashSet<Pos> = HashSet::new();
        let mut queue: VecDeque<&Pos> = VecDeque::from([from]);
        while let Some(p) = queue.pop_front() {
            for n in self.next.get(p).into_iter().flatten() {
                if self.loops.get(n) == Some(&c) && seen.insert(n.clone()) {
                    queue.push_back(n);
                }
            }
        }
        seen
    }

    /// Whether value `a` relays into value `b` around a cycle of relays of
    /// any kind, which the backstop may join.
    pub(super) fn on_one_cycle(&self, a: &Pos, b: &Pos) -> bool {
        self.loops
            .get(a)
            .is_some_and(|c| self.loops.get(b) == Some(c))
    }

    /// The earliest relay into value `i` of `event` from a value of its own
    /// class: the `emit` that makes it one with the rest (review rv51 F4).
    pub(super) fn relay_into(&self, event: &str, i: usize) -> Option<Rank> {
        let to: Pos = (event.to_owned(), i);
        self.into.get(&to)?.iter().copied().find(|r| {
            self.sites.get(r).is_some_and(|s| {
                s.touched
                    .get(i)
                    .into_iter()
                    .flatten()
                    .any(|k| self.classes.same((&s.bound, *k), (event, i)))
            })
        })
    }
}

/// The nodes of edge map `edges`, numbered in sorted order so the result
/// is the same from run to run, and their adjacency.
fn graph(edges: &HashMap<Pos, Vec<Pos>>) -> (Vec<Pos>, Vec<Vec<usize>>) {
    let mut nodes: Vec<&Pos> = edges
        .iter()
        .flat_map(|(f, ts)| std::iter::once(f).chain(ts))
        .collect();
    nodes.sort();
    nodes.dedup();
    let ids: HashMap<&Pos, usize> = nodes.iter().enumerate().map(|(i, p)| (*p, i)).collect();
    let mut adj = vec![Vec::new(); nodes.len()];
    for (from, tos) in edges {
        adj[ids[from]].extend(tos.iter().map(|t| ids[t]));
    }
    for a in &mut adj {
        a.sort_unstable();
    }
    (nodes.into_iter().cloned().collect(), adj)
}

/// Each value's strongly connected component in `edges`.
fn loops(edges: &HashMap<Pos, Vec<Pos>>) -> HashMap<Pos, usize> {
    let (nodes, adj) = graph(edges);
    let mut out = HashMap::new();
    for (c, comp) in components(&adj).into_iter().enumerate() {
        for n in comp {
            out.insert(nodes[n].clone(), c);
        }
    }
    out
}

/// Whether `outer` holds `inner` strictly inside it: an array, ring or
/// optional of it, at any depth.
pub(super) fn holds_inside(outer: &ldh_ir::ast::Type, inner: &ldh_ir::ast::Type) -> bool {
    use ldh_ir::ast::Type;
    let mut t = outer;
    while let Type::Optional(x) | Type::Array(x, _) | Type::Ring(x, _) = t {
        if **x == *inner {
            return true;
        }
        t = x;
    }
    false
}

/// The strongly connected components of the graph `adj`, by Tarjan's
/// algorithm run with a stack of its own (a cycle can be as long as the
/// program).
fn components(adj: &[Vec<usize>]) -> Vec<Vec<usize>> {
    const NONE: usize = usize::MAX;
    let n = adj.len();
    let (mut index, mut low, mut on) = (vec![NONE; n], vec![0; n], vec![false; n]);
    let (mut stack, mut out, mut next) = (Vec::new(), Vec::new(), 0);
    for s in 0..n {
        if index[s] != NONE {
            continue;
        }
        let mut call: Vec<(usize, usize)> = vec![(s, 0)];
        index[s] = next;
        low[s] = next;
        next += 1;
        stack.push(s);
        on[s] = true;
        while let Some(&(v, k)) = call.last() {
            if let Some(&w) = adj[v].get(k) {
                if let Some(top) = call.last_mut() {
                    top.1 += 1;
                }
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
                let mut comp = Vec::new();
                while let Some(w) = stack.pop() {
                    on[w] = false;
                    comp.push(w);
                    if w == v {
                        break;
                    }
                }
                out.push(comp);
            }
        }
    }
    out
}
