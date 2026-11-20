//! Where actors, scenes and top-level initializers name scene fields,
//! directly or through what they run (rulings ▸ Forty-eighth round 6,
//! question 222): a `proc`, `task` or `fn` names the fields its body names
//! and those its callees name, each with the place that names it.
//!
//! Two more kinds of body are followed the same way. **A field default**
//! (a record's or a union payload's) is evaluated where a construction
//! leaves its field out, or where a top-level `var` with no initializer
//! starts (question 558 (b); start_reach.rs). **A stored template**, a
//! top-level `var`'s or `let`'s or a table row's, has its holes read where
//! it is shown, not where it is stored (03 ▸ Templates; Revision 206,
//! confirmed in rulings ▸ Eighty-ninth round 6), so its holes are named
//! by the code that reads it: a body that reads such a `var`, `let` or
//! row names what their holes name (review rv107 F3), unless what it reads
//! holds no text, so cannot show the template (`r.n`; review rv108 F5).
//! A read that only
//! copies the template elsewhere counts too, since the checker does not
//! follow the copy to where it is shown; a top-level initializer's read
//! stores it again, so it makes that initializer's own template name the
//! fields instead, unless it passes the template to a parameter the `fn`
//! shows in a hole, which copies its glyphs as the initializer runs (08 ▸
//! D-SCENE-NOT-CURRENT ▸ Revision 451; shown_params.rs). A `var` holds
//! the templates written into it through `inout` parameters too, each a
//! body of its own: an initializer reads those written before it, any
//! other body all of them (global_writes.rs; Revision 541).
//!
//! A default and an initializer therefore each have two layers: what runs
//! when it is evaluated (outside its holes), and what its stored
//! templates read when shown (inside its holes, and the stored templates
//! it copies). A construction in a body counts both, since the body that
//! builds a value is where it is most often shown (as question 578 counts
//! a callee's holes at every call); a `var`'s start counts the first at
//! power-on and keeps the second as the `var`'s stored template.

use std::collections::{HashMap, HashSet};

use ldh_syntax::ast::{Item, ItemKind, Node};

use crate::components::components;
use crate::global_writes::Writes;
use crate::program::CheckedProgram;
use crate::shown_params::ShownParams;
use crate::start_reach::{Defaults, Of};

#[path = "scene_current_steps.rs"]
mod steps;
use steps::{Index, Mode, Step, field_starts, initializer, steps, table_defaults, wrote};

/// A source range, `(start, end)`.
pub(super) type Range = (usize, usize);

/// What a body that names a field is, for the label at the naming.
#[derive(Clone, Copy)]
pub(super) enum Who<'a> {
    /// A `proc`, `task` or `fn` (its keyword) and its name.
    Callable(&'static str, &'a str),
    /// A field default, by its index in [`Defaults::list`].
    Default(usize),
    /// A top-level `var`'s or `let`'s stored template: its keyword and name.
    Stored(&'static str, &'a str),
    /// A table's row: the table and the row's label, if it has one.
    Row(&'a str, Option<&'a str>),
    /// Every row of the table of this name, read by its name alone: one
    /// body between its readers and its rows (review rv133 F2), which
    /// names nothing itself.
    Table(&'a str),
}

impl Who<'_> {
    /// `fn seen`, `the default of E.b`, `let MSG`, `row A of table lines`.
    pub fn describe(&self, defaults: &Defaults<'_>) -> String {
        match *self {
            Who::Callable(word, name) | Who::Stored(word, name) => format!("{word} {name}"),
            Who::Default(i) => defaults.list[i].describe(),
            Who::Row(table, Some(row)) => format!("row {row} of table {table}"),
            Who::Row(table, None) => format!("a row of table {table}"),
            Who::Table(table) => format!("table {table}"),
        }
    }
}

/// The place in a body that names a field.
#[derive(Clone, Copy)]
pub(super) struct Via<'a> {
    pub file: usize,
    pub at: Range,
    pub who: Who<'a>,
}

/// A scene field named, and, when through what the naming runs, where
/// that names it.
#[derive(Clone, Copy)]
pub(super) struct Named<'a> {
    pub scene: &'a str,
    pub field: &'a str,
    pub via: Option<Via<'a>>,
}

/// One place an actor, scene or initializer names a field: the naming
/// itself, or a call, construction or read of what names it.
pub(super) struct Use<'a> {
    pub file: usize,
    pub item: Item<'a>,
    pub at: Range,
    pub named: Named<'a>,
}

/// One body: its file, what it is and its steps.
struct Body<'a> {
    file: usize,
    who: Who<'a>,
    steps: Vec<Step<'a>>,
}

pub(super) struct Uses<'a, 'd> {
    defaults: &'d Defaults<'a>,
    /// Each actor's and scene's body, and each top-level `var`'s and
    /// `let`'s initializer, which runs when no scene is current (rulings ▸
    /// Eighty-eighth round 8, question 523).
    callers: Vec<(usize, Item<'a>, Vec<Step<'a>>)>,
    /// Every body: each default's two layers (`2i` runs, `2i + 1` is
    /// shown), then the callables, the stored templates and the rows.
    bodies: Vec<Body<'a>>,
    /// The callables' bodies by name, the first of each name.
    callables: HashMap<&'a str, usize>,
}

impl<'a, 'd> Uses<'a, 'd> {
    pub fn collect(
        program: &CheckedProgram<'a>,
        defaults: &'d Defaults<'a>,
        shown: &ShownParams<'a>,
        writes: &Writes<'a>,
    ) -> Self {
        let mut uses = Uses {
            defaults,
            callers: Vec::new(),
            bodies: Vec::new(),
            callables: HashMap::new(),
        };
        // Each body's place, before any steps that reach it are walked.
        let mut index = Index {
            stored: HashMap::new(),
            rows: HashMap::new(),
            labels: HashMap::new(),
            tables: HashMap::new(),
            wrote: 0,
            shown,
            writes,
        };
        let n_defaults = defaults.list.len();
        let mut next = 2 * n_defaults;
        let mut pending: Vec<(usize, Item<'a>, Who<'a>, Option<Node<'a>>)> = Vec::new();
        for (file, parse) in program.files.iter().enumerate() {
            for item in parse.file().items() {
                let Some(name) = item.name().map(|n| n.text) else {
                    continue;
                };
                let word = match item.kind {
                    ItemKind::Proc => "proc",
                    ItemKind::Task => "task",
                    ItemKind::Fn => "fn",
                    ItemKind::Var | ItemKind::Const => {
                        if let std::collections::hash_map::Entry::Vacant(e) =
                            index.stored.entry(name)
                        {
                            e.insert(next);
                            let word = if item.kind == ItemKind::Var {
                                "var"
                            } else {
                                "let"
                            };
                            pending.push((file, item, Who::Stored(word, name), None));
                            next += 1;
                        }
                        continue;
                    }
                    ItemKind::Table => {
                        if index.rows.contains_key(name) {
                            continue;
                        }
                        index.tables.insert(name, next);
                        pending.push((file, item, Who::Table(name), None));
                        next += 1;
                        let mut rows = Vec::new();
                        for row in item.table_rows() {
                            let label = row.0.words().next().map(|w| w.text);
                            rows.push((label, next));
                            if let Some(l) = label {
                                index.labels.entry((name, l)).or_insert(next);
                            }
                            pending.push((file, item, Who::Row(name, label), Some(row.0)));
                            next += 1;
                        }
                        index.rows.insert(name, rows);
                        continue;
                    }
                    _ => continue,
                };
                if let std::collections::hash_map::Entry::Vacant(e) = uses.callables.entry(name) {
                    e.insert(next);
                    pending.push((file, item, Who::Callable(word, name), None));
                    next += 1;
                }
            }
        }
        index.wrote = next;
        let walk = |file: usize, n: Node<'a>, mode: Mode| {
            steps(program, defaults, &index, file, n, mode, false)
        };
        for (i, d) in defaults.list.iter().enumerate() {
            // A parameter's second layer is its default read as a shown
            // argument, where its `fn` shows the parameter (review rv130
            // F2).
            let second = match d.of {
                Of::Param { .. } => Mode::Body,
                _ => Mode::Shown,
            };
            for mode in [Mode::Run, second] {
                uses.bodies.push(Body {
                    file: d.file,
                    who: Who::Default(i),
                    steps: walk(d.file, d.expr, mode),
                });
            }
        }
        for (file, item, who, row) in pending {
            let steps = match who {
                // Its body: a parameter's default runs at a call that
                // leaves the parameter out (review rv130 F2).
                Who::Callable(..) => item
                    .callable()
                    .and_then(|c| c.body())
                    .map_or_else(Vec::new, |b| walk(file, b.0, Mode::Body)),
                Who::Stored(_, name) => {
                    let mut steps =
                        initializer(program, defaults, &index, file, &item, Mode::Shown);
                    // What defaults write into the `var`, wherever they
                    // run (review rv136 F1).
                    for &k in writes.unordered(name) {
                        steps.push(Step::Reaches(writes.list[k].at, index.wrote + k));
                    }
                    steps
                }
                Who::Row(..) => {
                    let mut steps = row.map_or_else(Vec::new, |r| walk(file, r, Mode::Shown));
                    steps.extend(table_defaults(program, defaults, &item, Mode::Shown));
                    steps
                }
                Who::Table(table) => {
                    let at = item
                        .name()
                        .map_or((0, 0), |n| (n.token.start, n.token.end()));
                    let rows = index.rows.get(table).into_iter().flatten();
                    rows.map(|&(_, b)| Step::Reaches(at, b)).collect()
                }
                Who::Default(_) => Vec::new(),
            };
            uses.bodies.push(Body { file, who, steps });
        }
        for (k, w) in writes.list.iter().enumerate() {
            uses.bodies.push(Body {
                file: w.file,
                who: Who::Stored("var", w.global),
                steps: wrote(program, defaults, &index, k),
            });
        }
        for (file, parse) in program.files.iter().enumerate() {
            for item in parse.file().items() {
                let steps = match item.kind {
                    ItemKind::Actor | ItemKind::Scene => {
                        let node = Node::new(item.syntax(), item.source_text());
                        let mut steps = walk(file, node, Mode::Body);
                        steps.extend(field_starts(program, defaults, &item));
                        steps.sort_by_key(|s| s.at().0);
                        steps
                    }
                    ItemKind::Var | ItemKind::Const => {
                        initializer(program, defaults, &index, file, &item, Mode::Run)
                    }
                    // Built at compile time, when no scene is current: what
                    // its rows' left-out defaults run.
                    ItemKind::Table if !item.table_rows().is_empty() => {
                        table_defaults(program, defaults, &item, Mode::Run)
                    }
                    _ => continue,
                };
                uses.callers.push((file, item, steps));
            }
        }
        uses
    }

    /// Whether any body names a scene's field: most programs' none does.
    pub fn any(&self) -> bool {
        let names = |s: &[Step<'_>]| s.iter().any(|s| matches!(s, Step::Names(..)));
        self.callers.iter().any(|(_, _, s)| names(s)) || self.bodies.iter().any(|b| names(&b.steps))
    }

    /// The defaults the bodies' labels describe.
    pub fn defaults(&self) -> &'d Defaults<'a> {
        self.defaults
    }

    /// Every place an actor, scene or initializer names a field, in source
    /// order within each body.
    pub fn places(&self) -> Vec<Use<'a>> {
        let graph = self.graph();
        let reached = |step: &Step<'a>| match *step {
            Step::Names(..) => None,
            Step::Calls(at, callee) => self.callables.get(callee).map(|&b| (at, b)),
            Step::Reaches(at, b) => Some((at, b)),
        };
        let roots: HashSet<usize> = self
            .callers
            .iter()
            .flat_map(|(_, _, steps)| steps.iter().filter_map(reached).map(|(_, b)| b))
            .collect();
        let names = self.names(&graph, &roots);
        let mut out = Vec::new();
        for (file, item, steps) in &self.callers {
            let at_use = |at, named| Use {
                file: *file,
                item: *item,
                at,
                named,
            };
            for step in steps {
                if let Step::Names(at, scene, field) = *step {
                    let via = None;
                    out.push(at_use(at, Named { scene, field, via }));
                } else if let Some((at, b)) = reached(step) {
                    let list = &names[&Gen::Body(b)];
                    out.extend(list.iter().map(|&named| at_use(at, named)));
                }
            }
        }
        out
    }

    /// The bodies each step of body `i` reaches.
    fn edges(&self, i: usize) -> impl Iterator<Item = usize> + '_ {
        self.bodies[i].steps.iter().filter_map(|s| match *s {
            Step::Calls(_, callee) => self.callables.get(callee).copied(),
            Step::Reaches(_, b) => Some(b),
            Step::Names(..) => None,
        })
    }

    /// The bodies' edges and strongly connected components, and each
    /// body's.
    fn graph(&self) -> Graph {
        let n = self.bodies.len();
        let calls: Vec<Vec<usize>> = (0..n).map(|i| self.edges(i).collect()).collect();
        let comps = components(&calls);
        let mut comp_of = vec![0; n];
        for (c, comp) in comps.iter().enumerate() {
            comp.iter().for_each(|&i| comp_of[i] = c);
        }
        Graph {
            calls,
            comps,
            comp_of,
        }
    }

    /// The fields each body in `roots` names, its own and those of what it
    /// reaches, each once at the first place found (as a caller reads it),
    /// keyed by [`Gen::Body`], with those of the other bodies whose list is
    /// kept. The call graph is acyclic (D-RECURSION, D-TYPE-HOLDS-ITSELF,
    /// D-RECURSION between `let`s), but a cycle beside that error is read
    /// whole: a body reaching into its own cycle names what the cycle
    /// names, each member's own names and what it reaches outside the
    /// cycle, member by member, so the result is the same whichever body is
    /// met first (review rv96 F2).
    ///
    /// A list is kept for each root, each body two others reach, each
    /// member of a cycle and each cycle, built callees first: the walk for
    /// one ([`Uses::walk`]) enters any other body, which one body alone
    /// reaches, and takes a kept list whole. So each body is walked once,
    /// and a list is copied only into the kept lists that reach it: copying
    /// every body's list into its callers' made a chain of n callables each
    /// naming a field cost n²/2 (leaf `J5Ak0Y`; rv111_probes.rs ▸
    /// prerelease_timing_rv111_scene_field_chain_is_linear), and walking from each
    /// root made n callers of a chain's links cost the same
    /// (rv96_probes.rs ▸ prerelease_timing_rv96_linearity).
    fn names(&self, g: &Graph, roots: &HashSet<usize>) -> HashMap<Gen, Vec<Named<'a>>> {
        let n = self.bodies.len();
        let mut reach = vec![false; n];
        let mut stack: Vec<usize> = roots.iter().copied().collect();
        while let Some(i) = stack.pop() {
            if !std::mem::replace(&mut reach[i], true) {
                stack.extend(g.calls[i].iter().copied());
            }
        }
        let mut callers = vec![0usize; n];
        for i in (0..n).filter(|&i| reach[i]) {
            g.calls[i].iter().for_each(|&j| callers[j] += 1);
        }
        let cyclic = |c: usize| {
            let comp = &g.comps[c];
            comp.len() > 1 || g.calls[comp[0]].contains(&comp[0])
        };
        let kept = |i: usize| roots.contains(&i) || callers[i] > 1 || cyclic(g.comp_of[i]);
        let mut lists = HashMap::new();
        for (c, comp) in g.comps.iter().enumerate() {
            if !comp.iter().any(|&i| reach[i]) {
                continue;
            }
            if cyclic(c) {
                let list = self.walk(g, Gen::Cycle(c), &lists, &kept);
                lists.insert(Gen::Cycle(c), list);
            }
            for &i in comp.iter().filter(|&&i| reach[i] && kept(i)) {
                let list = self.walk(g, Gen::Body(i), &lists, &kept);
                lists.insert(Gen::Body(i), list);
            }
        }
        lists
    }

    /// What `start` names, as [`Uses::names`] reads it: one walk without
    /// native recursion, entering each body (and each cycle, and each
    /// member read alone) once, since one met again names nothing new, and
    /// taking the list of each other body `kept` (and each cycle) from
    /// `lists`, built before it.
    fn walk(
        &self,
        g: &Graph,
        start: Gen,
        lists: &HashMap<Gen, Vec<Named<'a>>>,
        kept: &dyn Fn(usize) -> bool,
    ) -> Vec<Named<'a>> {
        let mut found = Found::default();
        let mut entered = HashSet::from([start]);
        let mut stack = vec![(start, 0)];
        while let Some(top) = stack.last_mut() {
            let (what, k) = *top;
            top.1 += 1;
            let child = match what {
                Gen::Cycle(c) => match g.comps[c].get(k) {
                    Some(&m) => Gen::Alone(m),
                    None => {
                        stack.pop();
                        continue;
                    }
                },
                Gen::Body(i) | Gen::Alone(i) => {
                    let b = &self.bodies[i];
                    let Some(step) = b.steps.get(k) else {
                        stack.pop();
                        continue;
                    };
                    let j = match *step {
                        Step::Names(at, scene, field) => {
                            found.push(Named {
                                scene,
                                field,
                                via: Some(Via {
                                    file: b.file,
                                    at,
                                    who: b.who,
                                }),
                            });
                            continue;
                        }
                        Step::Calls(_, callee) => match self.callables.get(callee) {
                            Some(&j) => j,
                            None => continue,
                        },
                        Step::Reaches(_, j) => j,
                    };
                    match what {
                        _ if g.comp_of[j] != g.comp_of[i] => Gen::Body(j),
                        Gen::Body(_) => Gen::Cycle(g.comp_of[i]),
                        // A member read alone: its reach into the cycle is
                        // the cycle's, already being read.
                        _ => continue,
                    }
                }
            };
            if !entered.insert(child) {
                continue;
            }
            let whole = match child {
                Gen::Body(j) => kept(j),
                Gen::Cycle(_) => true,
                Gen::Alone(_) => false,
            };
            if whole {
                let list = lists.get(&child).expect("a kept list is built first");
                list.iter().for_each(|&n| found.push(n));
            } else {
                stack.push((child, 0));
            }
        }
        found.list
    }
}

/// The bodies' edges and strongly connected components, every component
/// after those it reaches, and each body's component.
struct Graph {
    calls: Vec<Vec<usize>>,
    comps: Vec<Vec<usize>>,
    comp_of: Vec<usize>,
}

/// What [`Uses::walk`] reads: a body, whose reach into its own cycle reads
/// the cycle; a cycle, which reads each member alone; a member read alone,
/// whose reach into the cycle reads nothing.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Gen {
    Body(usize),
    Cycle(usize),
    Alone(usize),
}

/// The fields a body names, each (scene, field) once, at the first place
/// found, in the order found. The set makes each addition one hash: a scan
/// of the list made a chain of callables each naming its own field cost
/// the cube of its length (review rv98).
#[derive(Default)]
struct Found<'a> {
    list: Vec<Named<'a>>,
    seen: HashSet<(&'a str, &'a str)>,
}

impl<'a> Found<'a> {
    /// Adds `n` unless a field of its scene and name is already here.
    fn push(&mut self, n: Named<'a>) {
        if self.seen.insert((n.scene, n.field)) {
            self.list.push(n);
        }
    }
}
