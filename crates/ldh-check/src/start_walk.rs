//! The walk over what a top-level place's start runs (question 558 (b)):
//! its initializer outside a stored template's holes, each default it
//! reaches (start_reach.rs), and each `fn` body it calls.
//!
//! Each reached body, a default or a `fn`, is read once for the whole
//! program, and once per rule for what it holds that the rule picks
//! (review rv108 F1: a walk per `var` re-read a `fn` every `var` calls,
//! quadratic). A start walks the graph of bodies from what its
//! initializer reaches, each body once, entering only those from which
//! something the start would report can be reached, which one pass over
//! the graph's components finds for every body (review rv111 F2: a summary
//! per body of every key it reaches was quadratic in a chain of bodies).
//! So a start that reports nothing costs its roots alone; one that
//! reports walks only the bodies on the way to what it reports, which a
//! refused program can make long for many starts at once.

use std::collections::{HashMap, HashSet};

use ldh_syntax::NodeKind;
use ldh_syntax::ast::{Item, ItemKind, Node};

use crate::const_let::descendants;
use crate::program::{CheckedProgram, NodeKey, Resolution};
use crate::start_reach::{Defaults, outside_holes};
use crate::symbols::Def;

/// A body a start reaches: a default, or the body of a `fn` it calls.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Body<'a> {
    Default(usize),
    Fn(&'a str),
}

/// Each `fn` the program declares: its file and its body.
type FnBodies<'a> = HashMap<&'a str, (usize, Node<'a>)>;

/// The program's `fn`s and their bodies, the first of a name.
fn fn_bodies<'a>(program: &CheckedProgram<'a>) -> FnBodies<'a> {
    let mut out = HashMap::new();
    for (file, parse) in program.files.iter().enumerate() {
        for item in parse.file().items().filter(|i| i.kind == ItemKind::Fn) {
            let body = item.callable().and_then(|c| c.body());
            if let (Some(name), Some(body)) = (item.name(), body) {
                out.entry(name.text).or_insert((file, body.0));
            }
        }
    }
    out
}

/// One body a start can reach: what it is, its file, its nodes in source
/// order and the bodies they reach, by index, each once in order of
/// first reach.
struct Reached<'a> {
    body: Body<'a>,
    file: usize,
    nodes: Vec<Node<'a>>,
    edges: Vec<usize>,
}

/// A node a rule picked, in the body it stands in.
#[derive(Clone, Copy)]
pub(crate) struct Found<'a, K> {
    pub key: K,
    pub body: Body<'a>,
    pub file: usize,
    pub node: Node<'a>,
}

/// One step of a start: `root` is the range in the declaration through
/// which it runs (a node of the initializer, or the `var`'s name when it
/// has no initializer), `node` that node of the initializer, and `reached`
/// the bodies it reaches.
pub(crate) struct Root<'a> {
    pub root: (usize, usize),
    pub node: Option<Node<'a>>,
    pub reached: Vec<usize>,
}

/// Every default and `fn` body of the program and what each reaches.
/// Indices `0..defaults.list.len()` are the defaults, the `fn`s follow.
pub(crate) struct Reach<'p, 'a> {
    program: &'p CheckedProgram<'a>,
    defaults: &'p Defaults<'a>,
    fns: HashMap<&'a str, usize>,
    bodies: Vec<Reached<'a>>,
}

impl<'p, 'a> Reach<'p, 'a> {
    pub fn collect(program: &'p CheckedProgram<'a>, defaults: &'p Defaults<'a>) -> Self {
        let mut reach = Reach {
            program,
            defaults,
            fns: HashMap::new(),
            bodies: Vec::new(),
        };
        let fn_bodies = fn_bodies(program);
        let n = defaults.list.len();
        // A fixed order, so the summaries do not depend on hashing.
        let mut named: Vec<(&'a str, (usize, Node<'a>))> = fn_bodies.into_iter().collect();
        named.sort_unstable_by_key(|(_, (file, b))| (*file, b.range().0));
        for (k, (name, _)) in named.iter().enumerate() {
            reach.fns.insert(name, n + k);
        }
        let mut bodies = Vec::with_capacity(n + named.len());
        for (i, d) in defaults.list.iter().enumerate() {
            let nodes: Vec<Node<'a>> = outside_holes(d.expr).collect();
            bodies.push(reach.body(Body::Default(i), d.file, nodes));
        }
        for (name, (file, b)) in named {
            // A callee's holes count for every caller (rulings ▸
            // Eighty-ninth round 6, question 578).
            let nodes: Vec<Node<'a>> = descendants(b).collect();
            bodies.push(reach.body(Body::Fn(name), file, nodes));
        }
        reach.bodies = bodies;
        reach
    }

    fn body(&self, body: Body<'a>, file: usize, nodes: Vec<Node<'a>>) -> Reached<'a> {
        let mut edges = Vec::new();
        let mut seen = HashSet::new();
        for node in &nodes {
            for j in self.reaches(file, *node) {
                if seen.insert(j) {
                    edges.push(j);
                }
            }
        }
        Reached {
            body,
            file,
            nodes,
            edges,
        }
    }

    /// The bodies node `node` in `file` reaches: the defaults a call or
    /// construction leaves out, and the `fn` it calls.
    fn reaches(&self, file: usize, node: Node<'a>) -> Vec<usize> {
        let program = self.program;
        let mut out = self.defaults.left_out(program, file, node);
        if node.kind() == NodeKind::CallExpr
            && let Some(callee) = node.children().next()
            && callee.kind() == NodeKind::NameRef
            && program.resolutions.get(&NodeKey::of(file, callee))
                == Some(&Resolution::Item(Def::Fn))
            && let Some(&j) = self.fns.get(callee.text().trim())
        {
            out.push(j);
        }
        out
    }

    /// The steps of top-level `var` or `let` `item` in `file`: each node
    /// of its initializer outside its holes, in source order, with the
    /// bodies it reaches; a `var` with no initializer runs its type's
    /// defaults, through its name.
    pub fn roots(&self, file: usize, item: &Item<'a>) -> Vec<Root<'a>> {
        let Some(b) = item.binding() else {
            return Vec::new();
        };
        let Some(init) = b.init() else {
            if item.kind != ItemKind::Var {
                return Vec::new();
            }
            let Some(name) = b.name() else {
                return Vec::new();
            };
            let Some(ty) = self.program.symbols.globals.get(name.text) else {
                return Vec::new();
            };
            return vec![Root {
                root: (name.token.start, name.token.end()),
                node: None,
                reached: self.defaults.of_type(self.program, ty).to_vec(),
            }];
        };
        outside_holes(init.syntax())
            .map(|node| Root {
                root: node.range(),
                node: Some(node),
                reached: self.reaches(file, node),
            })
            .collect()
    }

    /// For each body, what `pick` picks among its own nodes, in source
    /// order.
    pub fn own<K>(
        &self,
        mut pick: impl FnMut(Body<'a>, usize, Node<'a>) -> Option<K>,
    ) -> Vec<Vec<Found<'a, K>>> {
        self.bodies
            .iter()
            .map(|b| {
                b.nodes
                    .iter()
                    .filter_map(|&node| {
                        pick(b.body, b.file, node).map(|key| Found {
                            key,
                            body: b.body,
                            file: b.file,
                            node,
                        })
                    })
                    .collect()
            })
            .collect()
    }

    /// For each body, the greatest of `best` over it and every body it
    /// reaches, `best(i)` being body `i`'s own: one pass over the
    /// components, each after those it reaches, so linear in the graph.
    pub fn reachable_max<V: Ord + Copy>(
        &self,
        best: impl Fn(usize) -> Option<V>,
    ) -> Vec<Option<V>> {
        let edges: Vec<Vec<usize>> = self.bodies.iter().map(|b| b.edges.clone()).collect();
        let mut out: Vec<Option<V>> = vec![None; edges.len()];
        for comp in components(&edges) {
            let mut v = None;
            for &i in &comp {
                v = v.max(best(i));
                for &j in &edges[i] {
                    v = v.max(out[j]);
                }
            }
            comp.iter().for_each(|&i| out[i] = v);
        }
        out
    }

    /// Walks the bodies reachable from `starts`, depth first in order of
    /// first reach, each once per `visits.begin()`, entering only those
    /// `enter` accepts, calling `visit` on each as it is entered: a body's
    /// own nodes come before what it reaches, as a start runs them. An
    /// explicit stack, so a long chain costs heap, not stack.
    pub fn walk(
        &self,
        visits: &mut Visits,
        starts: &[usize],
        enter: impl Fn(usize) -> bool,
        mut visit: impl FnMut(usize),
    ) {
        for &start in starts {
            if !enter(start) || !visits.first(start) {
                continue;
            }
            visit(start);
            let mut stack = vec![(start, 0)];
            while let Some(&mut (b, ref mut next)) = stack.last_mut() {
                let Some(&j) = self.bodies[b].edges.get(*next) else {
                    stack.pop();
                    continue;
                };
                *next += 1;
                if enter(j) && visits.first(j) {
                    visit(j);
                    stack.push((j, 0));
                }
            }
        }
    }

    /// A fresh set of visited bodies for [`Reach::walk`].
    pub fn visits(&self) -> Visits {
        Visits {
            mark: vec![0; self.bodies.len()],
            epoch: 0,
        }
    }
}

/// The bodies one walk has entered, cleared in constant time by
/// [`Visits::begin`].
pub(crate) struct Visits {
    mark: Vec<u32>,
    epoch: u32,
}

impl Visits {
    /// Starts a new walk: no body is visited.
    pub fn begin(&mut self) {
        self.epoch += 1;
    }

    /// Marks body `b` visited, and says whether it was not yet.
    fn first(&mut self, b: usize) -> bool {
        let first = self.mark[b] != self.epoch;
        self.mark[b] = self.epoch;
        first
    }
}

/// The strongly connected components of the graph whose node `i` has the
/// edges `edges[i]` (Tarjan's algorithm, with an explicit stack), each in
/// ascending order, every component after those it reaches.
pub(crate) fn components(edges: &[Vec<usize>]) -> Vec<Vec<usize>> {
    const NONE: usize = usize::MAX;
    let n = edges.len();
    let (mut index, mut low) = (vec![NONE; n], vec![0; n]);
    let mut on_stack = vec![false; n];
    let (mut stack, mut out) = (Vec::new(), Vec::new());
    let mut next = 0;
    for root in 0..n {
        if index[root] != NONE {
            continue;
        }
        let mut frames = vec![(root, 0)];
        index[root] = next;
        low[root] = next;
        next += 1;
        stack.push(root);
        on_stack[root] = true;
        while let Some(&(v, e)) = frames.last() {
            if let Some(&w) = edges[v].get(e) {
                frames.last_mut().expect("a frame").1 += 1;
                if index[w] == NONE {
                    index[w] = next;
                    low[w] = next;
                    next += 1;
                    stack.push(w);
                    on_stack[w] = true;
                    frames.push((w, 0));
                } else if on_stack[w] {
                    low[v] = low[v].min(index[w]);
                }
                continue;
            }
            frames.pop();
            if let Some(&(u, _)) = frames.last() {
                low[u] = low[u].min(low[v]);
            }
            if low[v] == index[v] {
                let mut comp = Vec::new();
                while let Some(w) = stack.pop() {
                    on_stack[w] = false;
                    comp.push(w);
                    if w == v {
                        break;
                    }
                }
                comp.sort_unstable();
                out.push(comp);
            }
        }
    }
    out
}
