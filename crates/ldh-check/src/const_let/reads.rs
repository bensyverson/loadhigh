//! The run-time state a top-level `let`'s initializer, a table's left-out
//! default, and each `fn` body and default they reach read (const_let.rs).
//!
//! Each body (a `fn`'s item, a default's expression) is reduced once to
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

use std::collections::{HashMap, HashSet};

use ldh_syntax::NodeKind;
use ldh_syntax::ast::Node;

use super::{RUN_TIME_BUILTINS, fn_reads, stream_rand};
use crate::program::{CheckedProgram, NodeKey, Resolution};
use crate::start_reach::Defaults;
use crate::symbols::Def;

/// A body searched for run-time state.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Body<'a> {
    /// The `fn` of this name: its whole item.
    Fn(&'a str),
    /// The default at this index of [`Defaults::list`].
    Default(usize),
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
    /// Each `fn` the program declares: its file and item.
    fns: &'p HashMap<&'a str, (usize, Node<'a>)>,
    defaults: &'p Defaults<'a>,
    /// The first run-time state each solved body reads.
    solved: HashMap<Body<'a>, Option<String>>,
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
    ) -> Self {
        Reads {
            program,
            fns,
            defaults,
            solved: HashMap::new(),
        }
    }

    /// The first name or call under `n`, in `file`, that reads run-time
    /// state, its callees' reads and its left-out defaults' included, and
    /// what it reads.
    pub(super) fn first(&mut self, file: usize, n: Node<'a>) -> Option<(Node<'a>, String)> {
        for (at, event) in self.events(file, n) {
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

    /// What each node under `n`, in `file`, reads or calls, in source
    /// order. A template's holes are read where it is shown, not where it
    /// is stored (03 ▸ Templates; question 154); a proc or a task in one
    /// is reported by const_let.rs ▸ calls_in_holes (question 156).
    fn events(&self, file: usize, n: Node<'a>) -> Vec<(Node<'a>, Event<'a>)> {
        let mut out = Vec::new();
        let mut stack = vec![n];
        while let Some(n) = stack.pop() {
            match n.kind() {
                NodeKind::Hole => continue,
                NodeKind::NameRef => {
                    if let Some(state) = self.name(file, n) {
                        out.push((n, Event::Reads(state)));
                    }
                    continue;
                }
                NodeKind::CallExpr => {
                    if let Some(event) = self.call(file, n) {
                        out.push((n, event));
                    }
                    self.left_out(file, n, &mut out);
                }
                // A payload variant written bare is a construction too.
                NodeKind::ImplicitMember | NodeKind::FieldExpr => self.left_out(file, n, &mut out),
                _ => {}
            }
            let start = stack.len();
            stack.extend(n.children());
            stack[start..].reverse();
        }
        out
    }

    /// What name `n` reads, when it is run-time state.
    fn name(&self, file: usize, n: Node<'a>) -> Option<String> {
        let text = n.text();
        match self.program.resolutions.get(&NodeKey::of(file, n))? {
            Resolution::Item(Def::Var) => Some(format!("var {text}")),
            Resolution::Builtin if RUN_TIME_BUILTINS.contains(&text) => Some(text.to_owned()),
            _ => None,
        }
    }

    /// What call `n` reads by what it calls: a proc, a task, a `fn` by
    /// its effect facts or else its body, `rand` on any stream.
    fn call(&self, file: usize, n: Node<'a>) -> Option<Event<'a>> {
        let program = self.program;
        let head = n.children().next()?;
        if head.kind() == NodeKind::NameRef {
            let text = head.text();
            let reads = |state: String| Some(Event::Reads(state));
            match program.resolutions.get(&NodeKey::of(file, head)) {
                Some(Resolution::Item(Def::Proc)) => return reads(format!("proc {text}")),
                Some(Resolution::Item(Def::Task)) => return reads(format!("task {text}")),
                Some(Resolution::Item(Def::Fn)) => {
                    if let Some(state) = fn_reads(program, text) {
                        return reads(state);
                    }
                    if let Some((&key, _)) = self.fns.get_key_value(text) {
                        return Some(Event::Calls(Body::Fn(key)));
                    }
                }
                _ if text == "rand" && program.symbols.def(text).is_none() => {
                    return reads("proc rand".into());
                }
                _ => {}
            }
        }
        stream_rand(program, head).map(|stream| Event::Reads(format!("rng {stream}")))
    }

    /// Each default call or construction `n` leaves out.
    fn left_out(&self, file: usize, n: Node<'a>, out: &mut Vec<(Node<'a>, Event<'a>)>) {
        for i in self.defaults.left_out(self.program, file, n) {
            out.push((n, Event::Calls(Body::Default(i))));
        }
    }

    /// What body `body` reads.
    fn events_of(&self, body: Body<'a>) -> Vec<Event<'a>> {
        let (file, n) = match body {
            Body::Fn(name) => self.fns[name],
            Body::Default(i) => {
                let d = &self.defaults.list[i];
                (d.file, d.expr)
            }
        };
        self.events(file, n).into_iter().map(|(_, e)| e).collect()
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
            Body::Default(i) => {
                let d = &self.defaults.list[i];
                (d.file, d.expr.range().0)
            }
        }
    }
}
