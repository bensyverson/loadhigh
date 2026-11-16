//! The run-time state a top-level `let`'s initializer, a table's left-out
//! default, and each `fn` body, default and stored template they reach
//! read (const_let.rs; what a body reads is walk.rs's).
//!
//! Each body (a `fn`'s item, a default's expression or the template it
//! holds, a top-level `let`'s stored template, a table's row) is reduced
//! once to
//! what it reads and calls, in source order, and each body's answer is
//! found once for every `let` and table (review rv108 F1: a search per
//! `let` re-read a `fn` every `let` calls). The bodies and their calls
//! form a graph, solved one strongly connected component at a time,
//! callees first, with explicit stacks: a recursion per call overflowed
//! on a long chain of `fn`s (review rv114 F5).
//!
//! A component with more than one body, or a body that calls itself, is
//! a cycle (refused beside as D-RECURSION). Every body on it reaches
//! every read any of them reaches, so each is solved with the whole
//! component, never mid-search with part of it (review rv111 F1: a
//! partial answer stored for every later `let` made the verdict depend
//! on the declaration order), and once (review rv114 F4: re-searching a
//! cycle for each `let` was quadratic). Which read a body on a cycle
//! names: the one its first calls reach, following each body's first
//! read or call into the cycle, when that path meets a read before it
//! closes; otherwise its own first read, past the calls into the cycle;
//! otherwise the cycle's first read in source order.

mod walk;

use std::collections::{HashMap, HashSet};

use ldh_syntax::ast::{ItemKind, Node};

use crate::program::CheckedProgram;
use crate::shown_params::ShownParams;
use crate::start_reach::Defaults;
use crate::template_walk::Mode;

/// A body searched for run-time state.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Body<'a> {
    /// The `fn` of this name: its body. A parameter's default is the
    /// call's that leaves it out (review rv130 F2).
    Fn(&'a str),
    /// The default at this index of [`Defaults::list`]: what it runs.
    Default(usize),
    /// The parameter default at this index, left out of a call to a `fn`
    /// that shows the parameter: read as a shown argument, a body.
    Passed(usize),
    /// The template the default at this index holds, read where shown.
    Shown(usize),
    /// The top-level `let` of this name's stored template.
    Stored(&'a str),
    /// The table of this name's row at this position.
    Row(&'a str, usize),
    /// Every row of the table of this name, read by its name alone: one
    /// body between its readers and its rows (review rv133 F2).
    Table(&'a str),
}

/// A table's rows: its file and start, each row's label and node, each
/// label's row (the first of each), and the defaults its columns leave
/// out.
struct Rows<'a> {
    file: usize,
    at: usize,
    rows: Vec<(Option<&'a str>, Node<'a>)>,
    labels: HashMap<&'a str, usize>,
    defaults: Vec<usize>,
}

/// What a node reads or calls.
enum Event<'a> {
    /// Run-time state, as the diagnostic names it (`var v`, `ticks`).
    Reads(String),
    /// A body evaluated with the node: a `fn` it calls, a default it
    /// leaves out.
    Calls(Body<'a>),
}

/// The answers of the bodies solved so far, and what solving needs.
pub(super) struct Reads<'p, 'a> {
    program: &'p CheckedProgram<'a>,
    /// Each `fn` the program declares: its file and body.
    fns: &'p HashMap<&'a str, (usize, Node<'a>)>,
    defaults: &'p Defaults<'a>,
    /// Each top-level `let`'s initializer, the first of each name: its
    /// file and node.
    stored: HashMap<&'a str, (usize, Node<'a>)>,
    /// Each table's rows, the first of each name.
    rows: HashMap<&'a str, Rows<'a>>,
    /// The first run-time state each solved body reads.
    solved: HashMap<Body<'a>, Option<String>>,
    /// The text parameters each `fn` shows in a hole.
    shown: &'p ShownParams<'a>,
}

/// A body on the explicit stack of [`Reads::solve`]'s search.
struct Frame<'a> {
    body: Body<'a>,
    /// The next of its events to follow.
    next: usize,
    /// Its order of discovery, and the least of those it reaches on the
    /// component stack (Tarjan's).
    index: usize,
    low: usize,
}

/// A body on a cycle's first read or call into the cycle.
enum First<'a> {
    Reads(String),
    Calls(Body<'a>),
}

impl<'p, 'a> Reads<'p, 'a> {
    pub(super) fn new(
        program: &'p CheckedProgram<'a>,
        fns: &'p HashMap<&'a str, (usize, Node<'a>)>,
        defaults: &'p Defaults<'a>,
        shown: &'p ShownParams<'a>,
    ) -> Self {
        let mut stored = HashMap::new();
        let mut rows = HashMap::new();
        for (file, parse) in program.files.iter().enumerate() {
            for item in parse.file().items() {
                let Some(name) = item.name().map(|n| n.text) else {
                    continue;
                };
                match item.kind {
                    ItemKind::Const => {
                        if let Some(init) = item.binding().and_then(|b| b.init()) {
                            stored.entry(name).or_insert((file, init.syntax()));
                        }
                    }
                    ItemKind::Table if !rows.contains_key(name) => {
                        let given: Vec<&str> =
                            item.table_columns().iter().map(|c| c.text).collect();
                        let defaults = program
                            .symbols
                            .tables
                            .get(name)
                            .map_or_else(Vec::new, |sig| {
                                defaults.left_out_of_record(program, sig.row, &given)
                            });
                        let table_rows: Vec<_> = item
                            .table_rows()
                            .into_iter()
                            .map(|r| (r.0.words().next().map(|w| w.text), r.0))
                            .collect();
                        let mut labels = HashMap::new();
                        for (k, (label, _)) in table_rows.iter().enumerate() {
                            if let Some(l) = label {
                                labels.entry(*l).or_insert(k);
                            }
                        }
                        rows.insert(
                            name,
                            Rows {
                                file,
                                at: item.name().map_or(0, |n| n.token.start),
                                rows: table_rows,
                                labels,
                                defaults,
                            },
                        );
                    }
                    _ => {}
                }
            }
        }
        Reads {
            program,
            fns,
            defaults,
            stored,
            rows,
            solved: HashMap::new(),
            shown,
        }
    }

    /// The first name or call under `n`, in `file`, that reads run-time
    /// state, its callees' reads and its left-out defaults' included, and
    /// what it reads.
    pub(super) fn first(&mut self, file: usize, n: Node<'a>) -> Option<(Node<'a>, String)> {
        for (at, event) in self.events(file, n, Mode::Run) {
            let state = match event {
                Event::Reads(state) => Some(state),
                Event::Calls(body) => self.answer(body),
            };
            if let Some(state) = state {
                return Some((at, state));
            }
        }
        None
    }

    /// The first run-time state body `body` reads.
    fn answer(&mut self, body: Body<'a>) -> Option<String> {
        if !self.solved.contains_key(&body) {
            self.solve(body);
        }
        self.solved.get(&body).cloned().flatten()
    }

    /// What body `body` reads.
    fn events_of(&self, body: Body<'a>) -> Vec<Event<'a>> {
        let default = |i: usize| (self.defaults.list[i].file, self.defaults.list[i].expr);
        let ((file, n), mode) = match body {
            Body::Fn(name) => (self.fns[name], Mode::Body),
            Body::Default(i) => (default(i), Mode::Run),
            Body::Passed(i) => (default(i), Mode::Body),
            Body::Shown(i) => (default(i), Mode::Shown),
            Body::Stored(name) => (self.stored[name], Mode::Shown),
            // A row's cells, and the templates of the defaults its
            // table's columns leave out, which every row takes.
            Body::Row(table, k) => {
                let rows = &self.rows[table];
                let cells = self.events(rows.file, rows.rows[k].1, Mode::Shown);
                let mut out: Vec<Event<'a>> = cells.into_iter().map(|(_, e)| e).collect();
                out.extend(rows.defaults.iter().map(|&i| Event::Calls(Body::Shown(i))));
                return out;
            }
            Body::Table(table) => {
                let rows = &self.rows[table].rows;
                return (0..rows.len())
                    .map(|k| Event::Calls(Body::Row(table, k)))
                    .collect();
            }
        };
        self.events(file, n, mode)
            .into_iter()
            .map(|(_, e)| e)
            .collect()
    }

    /// Solves `root` and every unsolved body it reaches, a strongly
    /// connected component at a time, callees first (Tarjan's, with an
    /// explicit stack).
    fn solve(&mut self, root: Body<'a>) {
        let mut events: HashMap<Body<'a>, Vec<Event<'a>>> = HashMap::new();
        let mut index: HashMap<Body<'a>, usize> = HashMap::new();
        let mut on_stack: HashSet<Body<'a>> = HashSet::new();
        let mut stack: Vec<Body<'a>> = Vec::new();
        let mut frames: Vec<Frame<'a>> = Vec::new();
        // The body to search next, entered at the loop's top.
        let mut enter = Some(root);
        loop {
            if let Some(body) = enter.take() {
                let i = index.len();
                index.insert(body, i);
                events.insert(body, self.events_of(body));
                on_stack.insert(body);
                stack.push(body);
                frames.push(Frame {
                    body,
                    next: 0,
                    index: i,
                    low: i,
                });
            }
            let Some(top) = frames.last_mut() else { break };
            let next = events[&top.body].get(top.next).map(|e| match e {
                Event::Calls(b) => Some(*b),
                Event::Reads(_) => None,
            });
            match next {
                Some(call) => {
                    top.next += 1;
                    let Some(b) = call else { continue };
                    if self.solved.contains_key(&b) {
                        continue;
                    }
                    match index.get(&b) {
                        Some(&i) if on_stack.contains(&b) => top.low = top.low.min(i),
                        Some(_) => {}
                        None => enter = Some(b),
                    }
                }
                None => {
                    let done = frames.pop().expect("the top frame");
                    if done.low == done.index {
                        let mut members = Vec::new();
                        loop {
                            let b = stack.pop().expect("the component's bodies");
                            on_stack.remove(&b);
                            members.push(b);
                            if b == done.body {
                                break;
                            }
                        }
                        let bodies: Vec<_> = members
                            .iter()
                            .map(|b| (*b, events.remove(b).unwrap_or_default()))
                            .collect();
                        self.settle(&bodies);
                    }
                    if let Some(parent) = frames.last_mut() {
                        parent.low = parent.low.min(done.low);
                    }
                }
            }
        }
    }

    /// Records the answer of each body of one strongly connected
    /// component, given its events; every body it calls outside the
    /// component is solved.
    fn settle(&mut self, bodies: &[(Body<'a>, Vec<Event<'a>>)]) {
        let inside: HashSet<Body<'a>> = bodies.iter().map(|(b, _)| *b).collect();
        let cycle = bodies.len() > 1
            || bodies
                .iter()
                .any(|(b, es)| es.iter().any(|e| matches!(e, Event::Calls(c) if c == b)));
        // Each body's first read or call into the component, and its own
        // first read past those calls: a read, or a call out whose body
        // reads.
        let mut first: HashMap<Body<'a>, First<'a>> = HashMap::new();
        let mut own: HashMap<Body<'a>, String> = HashMap::new();
        for (body, es) in bodies {
            for e in es {
                let state = match e {
                    Event::Reads(state) => Some(state.clone()),
                    Event::Calls(b) if inside.contains(b) => {
                        first.entry(*body).or_insert(First::Calls(*b));
                        None
                    }
                    Event::Calls(b) => self.solved.get(b).cloned().flatten(),
                };
                if let Some(state) = state {
                    first
                        .entry(*body)
                        .or_insert_with(|| First::Reads(state.clone()));
                    own.insert(*body, state);
                    break;
                }
            }
        }
        if !cycle {
            for (body, _) in bodies {
                let found = own.remove(body);
                self.solved.insert(*body, found);
            }
            return;
        }
        let mut ordered: Vec<Body<'a>> = inside.iter().copied().collect();
        ordered.sort_by_key(|b| self.position(*b));
        let cycle_read = ordered.iter().find_map(|b| own.get(b)).cloned();
        // The read each body's first calls reach, following each body's
        // first read or call; none where that path closes on itself.
        let mut path: HashMap<Body<'a>, Option<String>> = HashMap::new();
        for &start in &ordered {
            let mut trail = Vec::new();
            let mut on_trail = HashSet::new();
            let mut at = start;
            let found = loop {
                if let Some(found) = path.get(&at) {
                    break found.clone();
                }
                match first.get(&at) {
                    Some(First::Reads(state)) => break Some(state.clone()),
                    Some(First::Calls(next)) if on_trail.insert(at) => {
                        trail.push(at);
                        at = *next;
                    }
                    _ => break None,
                }
            };
            for b in trail {
                path.insert(b, found.clone());
            }
        }
        for body in ordered {
            let found = path
                .get(&body)
                .cloned()
                .flatten()
                .or_else(|| own.get(&body).cloned())
                .or_else(|| cycle_read.clone());
            self.solved.insert(body, found);
        }
    }

    /// Where body `body` is declared: its file, then its start.
    fn position(&self, body: Body<'a>) -> (usize, usize) {
        match body {
            Body::Fn(name) => {
                let (file, item) = self.fns[name];
                (file, item.range().0)
            }
            Body::Default(i) | Body::Passed(i) | Body::Shown(i) => {
                let d = &self.defaults.list[i];
                (d.file, d.expr.range().0)
            }
            Body::Stored(name) => {
                let (file, init) = self.stored[name];
                (file, init.range().0)
            }
            Body::Row(table, k) => {
                let rows = &self.rows[table];
                (rows.file, rows.rows[k].1.range().0)
            }
            Body::Table(table) => {
                let rows = &self.rows[table];
                (rows.file, rows.at)
            }
        }
    }
}
