//! The walk over what a top-level place's start runs (question 558 (b)):
//! its initializer outside a stored template's holes, each default it
//! reaches (start_reach.rs), each `fn` body it calls, and the holes of
//! each stored template those copy, read in template_walk.rs's modes: a
//! `fn` that reads a stored template, a top-level `var`'s or `let`'s or a
//! table row's, reads its holes as it runs, and so does an initializer or
//! a default that passes one to a parameter its `fn` shows in a hole, or
//! leaves out such a parameter whose default holds one (03 Revision 300;
//! shown_params.rs; review rv130 F3), and a body that leaves out a `fn`'s
//! text default reads it whether or not the `fn` shows it (question 726
//! (a)). A `var` shown holds its own template and those written into it
//! through `inout` parameters before the read, in declaration order, or by
//! a default (global_writes.rs; review rv136 F1).
//!
//! Each reached body, a default, a `fn` or a stored template, is read
//! once for the whole program, and once per rule for what it holds that
//! the rule picks (review rv108 F1: a walk per `var` re-read a `fn` every
//! `var` calls, quadratic). A start walks the graph of bodies from what
//! its initializer reaches, each body once, entering only those from
//! which something the start would report can be reached, which one pass
//! over the graph's components finds for every body (review rv111 F2: a
//! summary per body of every key it reaches was quadratic in a chain of
//! bodies). So a start that reports nothing costs its roots alone; one
//! that reports walks only the bodies on the way to what it reports,
//! which a refused program can make long for many starts at once. A rule
//! that reports each found node once, at the first start, shares one
//! [`Visits`] across the starts instead, so all of them together enter
//! each body once (decl_calls.rs ▸ StartCalls; review rv252 F4).

use std::collections::HashMap;

use ldh_syntax::NodeKind;
use ldh_syntax::ast::{Item, ItemKind, Node};

use crate::components::components;
use crate::global_writes::Writes;
use crate::program::{CheckedProgram, NodeKey, Resolution};
use crate::shown_params::ShownParams;
use crate::start_reach::{Defaults, Of};
use crate::symbols::Def;
use crate::template_walk::{Layer, Met, Mode, Stored, Walker};

mod visits;
mod wrote;
pub(crate) use visits::Visits;
use wrote::Gathered;

/// A body a start reaches.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Body<'a> {
    /// What the default at this index of [`Defaults::list`] runs.
    Default(usize),
    /// The parameter default at this index, left out of a call to a `fn`
    /// that shows the parameter: read as a shown argument, a body.
    Passed(usize),
    /// The template the record's or payload's default at this index
    /// holds, read where shown.
    Shown(usize),
    /// The body of the `fn` of this name.
    Fn(&'a str),
    /// The stored template of the top-level `var` or `let` of this name.
    Stored(&'a str),
    /// The row at this position of the table of this name.
    Row(&'a str, usize),
    /// Every row of the table of this name, read by its name alone: one
    /// body between its readers and its rows, so `n` readers of `n` rows
    /// cost `2n` edges, not `n²` (review rv133 F2). It has no nodes.
    Table(&'a str),
    /// What the write at this index of [`Writes::list`] stores into its
    /// `var`, and what the `var` held before it.
    Wrote(usize),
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

/// A table's rows: its file, its item, each row's label and node, and
/// each label's row, the first of each label.
type Rows<'a> = (
    usize,
    Item<'a>,
    Vec<(Option<&'a str>, Node<'a>)>,
    HashMap<&'a str, usize>,
);

/// Every body of the program a start can reach and what each reaches.
pub(crate) struct Reach<'p, 'a> {
    program: &'p CheckedProgram<'a>,
    defaults: &'p Defaults<'a>,
    shown: &'p ShownParams<'a>,
    writes: &'p Writes<'a>,
    /// Each body's index in `bodies`.
    ids: HashMap<Body<'a>, usize>,
    /// Each top-level `var` and `let`, the first of each name: its file
    /// and item.
    stored: HashMap<&'a str, (usize, Item<'a>)>,
    /// Each table's rows, the first of each name.
    rows: HashMap<&'a str, Rows<'a>>,
    bodies: Vec<Reached<'a>>,
}

impl<'p, 'a> Reach<'p, 'a> {
    pub fn collect(
        program: &'p CheckedProgram<'a>,
        defaults: &'p Defaults<'a>,
        shown: &'p ShownParams<'a>,
        writes: &'p Writes<'a>,
    ) -> Self {
        let mut reach = Reach {
            program,
            defaults,
            shown,
            writes,
            ids: HashMap::new(),
            stored: HashMap::new(),
            rows: HashMap::new(),
            bodies: Vec::new(),
        };
        // Every body, in a fixed order, so the summaries do not depend on
        // hashing; each one's index is known before any is walked.
        let mut keys: Vec<Body<'a>> = Vec::new();
        for (i, d) in defaults.list.iter().enumerate() {
            keys.push(Body::Default(i));
            keys.push(match d.of {
                Of::Param { .. } => Body::Passed(i),
                _ => Body::Shown(i),
            });
        }
        let mut named: Vec<(&'a str, (usize, Node<'a>))> = fn_bodies(program).into_iter().collect();
        named.sort_unstable_by_key(|(_, (file, b))| (*file, b.range().0));
        keys.extend(named.iter().map(|(name, _)| Body::Fn(name)));
        for (file, parse) in program.files.iter().enumerate() {
            for item in parse.file().items() {
                let Some(name) = item.name().map(|n| n.text) else {
                    continue;
                };
                match item.kind {
                    ItemKind::Var | ItemKind::Const if !reach.stored.contains_key(name) => {
                        reach.stored.insert(name, (file, item));
                        keys.push(Body::Stored(name));
                    }
                    ItemKind::Table if !reach.rows.contains_key(name) => {
                        let rows: Vec<_> = item
                            .table_rows()
                            .into_iter()
                            .map(|r| (r.0.words().next().map(|w| w.text), r.0))
                            .collect();
                        let mut labels = HashMap::new();
                        for (k, (label, _)) in rows.iter().enumerate() {
                            if let Some(l) = label {
                                labels.entry(*l).or_insert(k);
                            }
                        }
                        keys.push(Body::Table(name));
                        keys.extend((0..rows.len()).map(|k| Body::Row(name, k)));
                        reach.rows.insert(name, (file, item, rows, labels));
                    }
                    _ => {}
                }
            }
        }
        keys.extend((0..writes.list.len()).map(Body::Wrote));
        reach.ids = keys.iter().enumerate().map(|(k, b)| (*b, k)).collect();
        let fns: HashMap<&'a str, (usize, Node<'a>)> = named.into_iter().collect();
        let bodies = keys
            .into_iter()
            .map(|body| reach.reached(body, &fns))
            .collect();
        reach.bodies = bodies;
        reach
    }

    /// What body `body` holds and reaches; `fns` are the `fn`s' bodies.
    fn reached(&self, body: Body<'a>, fns: &HashMap<&'a str, (usize, Node<'a>)>) -> Reached<'a> {
        let default = |i: usize| (self.defaults.list[i].file, self.defaults.list[i].expr);
        let (file, n, mode) = match body {
            Body::Default(i) => (default(i).0, Some(default(i).1), Mode::Run),
            Body::Passed(i) => (default(i).0, Some(default(i).1), Mode::Body),
            Body::Shown(i) => (default(i).0, Some(default(i).1), Mode::Shown),
            Body::Fn(name) => (fns[name].0, Some(fns[name].1), Mode::Body),
            Body::Stored(name) => {
                let (file, item) = self.stored[name];
                let init = item.binding().and_then(|b| b.init()).map(|e| e.syntax());
                (file, init, Mode::Shown)
            }
            Body::Row(table, k) => {
                let (file, _, rows, _) = &self.rows[table];
                (*file, Some(rows[k].1), Mode::Shown)
            }
            Body::Table(table) => {
                let (file, _, rows, _) = &self.rows[table];
                let edges = (0..rows.len())
                    .filter_map(|k| self.ids.get(&Body::Row(table, k)).copied())
                    .collect();
                return Reached {
                    body,
                    file: *file,
                    nodes: Vec::new(),
                    edges,
                };
            }
            Body::Wrote(k) => return self.wrote(k),
        };
        let mut got = Gathered::default();
        // A `var`'s initializer reads the others as they stand at its
        // start; any other body may run anywhere.
        let dated = matches!(body, Body::Stored(_));
        if let Some(n) = n {
            self.gather(file, n, mode, dated, &mut got);
        }
        // The templates a value starts with when its declaration gives
        // none: a `var`'s type's defaults with no initializer, a table's
        // columns' left out of every row.
        let held: Vec<usize> = match body {
            Body::Stored(name) if n.is_none() => {
                let (_, item) = self.stored[name];
                let ty = item
                    .binding()
                    .and_then(|b| b.name())
                    .and_then(|v| self.program.symbols.globals.get(v.text));
                ty.map_or_else(Vec::new, |ty| {
                    self.defaults.of_type(self.program, ty).to_vec()
                })
            }
            Body::Row(table, _) => {
                let (_, item, _, _) = &self.rows[table];
                let sig = item
                    .name()
                    .and_then(|t| self.program.symbols.tables.get(t.text));
                let given: Vec<&str> = item.table_columns().iter().map(|c| c.text).collect();
                sig.map_or_else(Vec::new, |sig| {
                    self.defaults
                        .left_out_of_record(self.program, sig.row, &given)
                })
            }
            _ => Vec::new(),
        };
        for i in held {
            if let Some(&j) = self.ids.get(&Body::Shown(i)) {
                got.add(j);
            }
        }
        // What defaults write into the `var`, wherever they run.
        if let Body::Stored(name) = body {
            for &k in self.writes.unordered(name) {
                got.add(self.ids[&Body::Wrote(k)]);
            }
        }
        Reached {
            body,
            file,
            nodes: got.nodes,
            edges: got.edges,
        }
    }

    fn walker(&self) -> Walker<'p, 'a> {
        Walker {
            program: self.program,
            defaults: self.defaults,
            shown: self.shown,
        }
    }

    /// Whether table `table` has a row labeled `label`.
    fn has_row(&self, table: &str, label: &str) -> bool {
        self.rows
            .get(table)
            .is_some_and(|(_, _, _, labels)| labels.contains_key(label))
    }

    /// The bodies node `m` in `file` reaches: the defaults it leaves out,
    /// the `fn` it calls, and the stored template it reads, a `var`'s as
    /// it stands at `m` when `dated`.
    fn edges(&self, file: usize, m: &Met<'a>, dated: bool) -> Vec<usize> {
        let program = self.program;
        let mut out: Vec<usize> = Vec::new();
        for &(i, layer) in &m.defaults {
            let body = match layer {
                Layer::Run => Body::Default(i),
                Layer::Passed => Body::Passed(i),
                Layer::Shown => Body::Shown(i),
            };
            out.extend(self.ids.get(&body));
        }
        let node = m.node;
        if m.live
            && node.kind() == NodeKind::CallExpr
            && let Some(callee) = node.children().next()
            && callee.kind() == NodeKind::NameRef
            && program.resolutions.get(&NodeKey::of(file, callee))
                == Some(&Resolution::Item(Def::Fn))
        {
            out.extend(self.ids.get(&Body::Fn(callee.text().trim())));
        }
        match m.stored {
            Some(Stored::Global(name, _)) => {
                let at = dated.then_some((file, node.range().0));
                out.extend(self.global(name, at));
            }
            Some(Stored::Rows(table)) => {
                if let Some((&key, _)) = self.rows.get_key_value(table) {
                    out.extend(self.ids.get(&Body::Table(key)));
                }
            }
            Some(Stored::Row(table, label)) => {
                if let Some((&key, (_, _, _, labels))) = self.rows.get_key_value(table)
                    && let Some(&k) = labels.get(label)
                {
                    out.extend(self.ids.get(&Body::Row(key, k)));
                }
            }
            None => {}
        }
        out
    }

    /// `the default of Q.a`, `fn g`, `let V`, `row A of table lines`: what
    /// body `body` is, for a label.
    pub fn describe(&self, body: Body<'a>) -> String {
        match body {
            Body::Default(i) | Body::Passed(i) | Body::Shown(i) => self.defaults.list[i].describe(),
            Body::Fn(name) => format!("fn {name}"),
            Body::Stored(name) => match self.stored.get(name) {
                Some((_, item)) if item.kind == ItemKind::Var => format!("var {name}"),
                _ => format!("let {name}"),
            },
            Body::Row(table, k) => match self.rows.get(table).and_then(|r| r.2[k].0) {
                Some(row) => format!("row {row} of table {table}"),
                None => format!("a row of table {table}"),
            },
            Body::Table(table) => format!("table {table}"),
            Body::Wrote(k) => format!("var {}", self.writes.list[k].global),
        }
    }

    /// The steps of top-level `var` or `let` `item` in `file`: each node
    /// of its initializer that runs at its start, outside its holes but
    /// inside an argument its `fn` shows, in source order, with the bodies
    /// it reaches; a `var` with no initializer runs its type's defaults,
    /// through its name.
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
            let defaults = self.defaults.of_type(self.program, ty);
            return vec![Root {
                root: (name.token.start, name.token.end()),
                node: None,
                reached: defaults
                    .iter()
                    .filter_map(|&i| self.ids.get(&Body::Default(i)).copied())
                    .collect(),
            }];
        };
        self.run_roots(file, init.syntax(), true)
    }

    /// The steps of expression `expr` in `file`, run where no body holds
    /// it and not at power-on: a scene's map index or a legend spawn's
    /// argument at the scene's start, a raster band as the screen is
    /// drawn. A `var` it reads may have been written since its start.
    pub fn expr_roots(&self, file: usize, expr: Node<'a>) -> Vec<Root<'a>> {
        self.run_roots(file, expr, false)
    }

    /// Each node of `expr` that runs, as [`Reach::roots`] reads an
    /// initializer; a `var` read as it stands there when `dated`.
    fn run_roots(&self, file: usize, expr: Node<'a>, dated: bool) -> Vec<Root<'a>> {
        let mut out = Vec::new();
        self.walker().walk(
            file,
            expr,
            Mode::Run,
            |t, l| self.has_row(t, l),
            |m| {
                out.push(Root {
                    root: m.node.range(),
                    node: Some(m.node),
                    reached: self.edges(file, &m, dated),
                });
            },
        );
        out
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
        self.reachable_join(best, |v, w| *v = (*v).max(*w))
    }

    /// For each body, its own summary `own(i)` joined with every body's it
    /// reaches by `join`, as [`Reach::reachable_max`] joins by the
    /// greatest: linear in the graph when a join costs a constant.
    pub fn reachable_join<V: Clone>(
        &self,
        own: impl Fn(usize) -> V,
        join: impl Fn(&mut V, &V),
    ) -> Vec<V> {
        let edges: Vec<Vec<usize>> = self.bodies.iter().map(|b| b.edges.clone()).collect();
        let mut out: Vec<Option<V>> = vec![None; edges.len()];
        for comp in components(&edges) {
            let mut v: Option<V> = None;
            for &i in &comp {
                let mine = own(i);
                match &mut v {
                    Some(v) => join(v, &mine),
                    None => v = Some(mine),
                }
                for &j in &edges[i] {
                    if let (Some(v), Some(w)) = (&mut v, &out[j]) {
                        join(v, w);
                    }
                }
            }
            comp.iter().for_each(|&i| out[i] = v.clone());
        }
        out.into_iter()
            .map(|v| v.expect("every body is in a component"))
            .collect()
    }
}
