//! The effect check's normal form of a unit's code (effects.rs): the
//! events along each path of the code, as a shared graph, with calls
//! expanded, so two programs' code compares by node.
//!
//! A node is an event followed by the rest, a branch, or the end of a
//! path (a terminator that leaves the block's code: a wait, an end, a
//! `goto` of a scene, a loop's step; the blocks it names are compared as
//! roots of their own). A jump that closes a loop is a [`Node::Back`] of
//! the block it returns to: block numbers are kept by every pass (inlining
//! only appends blocks), so a loop's head is compared by number.
//!
//! What the passes may do to the paths, and what the comparison allows
//! ([`Graph::refines`]):
//!
//! - split a block at a call, or splice a callee into it: paths are the
//!   same (blocks are walked through `goto`, calls through their callees);
//! - drop a branch whose test they know: the after path is one arm of the
//!   before branch, when fold, run on the before block, takes that arm;
//! - swap two stores of a block whose bytes are apart (folding a chain of
//!   adds does), or store a place twice where the program stored it once
//!   (a value computed into a temporary then copied to its place, computed
//!   in the place instead: `live`'s coalescing): each run of plain stores,
//!   wherever the blocks it crosses begin and end, is compared by
//!   [`Graph::same_run`], which keeps what an op between the stores reads
//!   in view.
//!
//! Nothing here recurses with the program's size: the walk and the
//! comparison keep their own stacks, so a long script costs memory, not the
//! thread's stack.

use std::collections::HashMap;

use ldh_tables::Scalar;

use crate::effect_form::{BASED, Event, Reads};

pub(crate) type NodeId = usize;
pub(crate) type EventId = usize;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Node {
    End(String),
    Seq(EventId, NodeId),
    /// A test, and, on the before side, the arm fold takes when it knows
    /// the test.
    Branch(NodeId, NodeId, Option<bool>),
    /// A jump back to the head of a loop, which is named by what the code
    /// does from there ([`Sig`]).
    Back(usize),
}

/// A script's or a routine's code, by index.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Unit {
    Script(usize),
    Routine(usize),
}

/// Why a unit has no normal form.
#[derive(Debug)]
pub(crate) enum Fail {
    /// A jump or a call to something that is not there.
    Dangling(String),
    /// More work than the check allows a unit.
    TooBig,
}

/// The nodes of every unit of both programs compared, interned.
#[derive(Default)]
pub(crate) struct Graph {
    nodes: Vec<Node>,
    index: HashMap<Node, NodeId>,
    pub events: Vec<Event>,
    /// Each event's place, by the number its key has.
    pub place_of: Vec<usize>,
    places: HashMap<String, usize>,
    event_ix: HashMap<Event, EventId>,
    refined: HashMap<(NodeId, NodeId), bool>,
    sigs: Vec<Sig>,
    sig_ix: HashMap<Sig, usize>,
}

/// Where two paths part.
pub(crate) struct Divergence {
    /// How many events they share first.
    pub at: usize,
    pub before: String,
    pub after: String,
}

/// What the code does from a block, shallowly: the places of its first
/// events, through gotos, up to a branch, a call, a return or the cap.
/// It names a loop's head: a pass may renumber blocks (inlining puts a
/// callee's at the end of its caller's) but not change what the head does
/// first.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Sig {
    /// Each run of stores as the set of its places, and each other event
    /// alone, in order.
    pub segs: Vec<Vec<usize>>,
    /// Whether the code goes on past them in a way that a pass may change
    /// (a branch it narrows, a call it inlines, a return into a caller).
    pub open: bool,
}

/// A store of a run, with what it keeps of the stores it replaced.
#[derive(Clone)]
struct Ent {
    e: EventId,
    place: usize,
    /// For a sum of a constant to its own place, the sum the run adds.
    delta: Option<(i64, Scalar)>,
    /// A constant store, or a constant then a sum on it.
    konst: bool,
    /// Where the store is in the run, counting the stores dropped.
    at: usize,
}

/// What two runs read, to compare them by (`Graph::held`).
struct Held {
    by_place: HashMap<usize, Reads>,
}

impl Held {
    fn of(&self, place: usize) -> &Reads {
        static NONE: Reads = Reads {
            any: false,
            spans: Vec::new(),
        };
        self.by_place.get(&place).unwrap_or(&NONE)
    }
}

/// What the check does next for a comparison it has opened.
struct Goal {
    key: (NodeId, NodeId),
    alike: Option<(NodeId, NodeId, NodeId, NodeId)>,
    narrow: Option<NodeId>,
    stage: u8,
}

enum Start {
    Done(bool),
    Open(Goal),
}

enum Ask {
    Of(NodeId, NodeId),
    Done(bool),
}

impl Graph {
    pub(crate) fn mk(&mut self, n: Node) -> NodeId {
        if let Some(&id) = self.index.get(&n) {
            return id;
        }
        let id = self.nodes.len();
        self.nodes.push(n.clone());
        self.index.insert(n, id);
        id
    }

    /// Starts a unit's comparison: no verdict of another unit's stands.
    pub(crate) fn begin_unit(&mut self) {
        self.refined.clear();
    }

    pub(crate) fn event(&mut self, e: Event) -> EventId {
        if let Some(&id) = self.event_ix.get(&e) {
            return id;
        }
        let id = self.events.len();
        let next = self.places.len();
        let place = *self.places.entry(e.key.clone()).or_insert(next);
        self.place_of.push(place);
        self.event_ix.insert(e.clone(), id);
        self.events.push(e);
        id
    }

    pub(crate) fn place(&mut self, key: &str) -> usize {
        let next = self.places.len();
        *self.places.entry(key.to_owned()).or_insert(next)
    }

    pub(crate) fn sig(&mut self, s: Sig) -> usize {
        if let Some(&id) = self.sig_ix.get(&s) {
            return id;
        }
        let id = self.sigs.len();
        self.sigs.push(s.clone());
        self.sig_ix.insert(s, id);
        id
    }

    /// Whether two loop heads do the same: the same first events, up to
    /// where one's code goes on in a way a pass may change.
    fn same_head(&self, p: usize, q: usize) -> bool {
        let (a, b) = (&self.sigs[p], &self.sigs[q]);
        let subset = |x: &[usize], y: &[usize]| x.iter().all(|p| y.contains(p));
        let n = a.segs.len().min(b.segs.len());
        if a.segs.len() != b.segs.len() {
            // The shorter stops where a pass may change what comes next.
            let shorter = if a.segs.len() < b.segs.len() { a } else { b };
            if !shorter.open {
                return false;
            }
        }
        let Some(last) = n.checked_sub(1) else {
            return true;
        };
        a.segs[..last] == b.segs[..last] && {
            let (x, y) = (&a.segs[last], &b.segs[last]);
            // A run the code stops in the middle of is part of the other's.
            x == y
                || a.segs.len() == n && a.open && subset(x, y)
                || b.segs.len() == n && b.open && subset(y, x)
        }
    }

    pub(crate) fn mark(&mut self, reads: Reads) -> EventId {
        self.event(Event::mark(reads))
    }

    /// The plain stores (and the reads between them) `n` starts with, and
    /// the node after them.
    fn run_of(&self, mut n: NodeId) -> (Vec<EventId>, NodeId) {
        let mut run = Vec::new();
        while let Node::Seq(e, rest) = self.nodes[n] {
            if !self.events[e].plain {
                break;
            }
            run.push(e);
            n = rest;
        }
        (run, n)
    }

    /// What two runs say each place's stores read: what the stores of the
    /// place, and the ops before them since the store before, read, in both
    /// runs. A pass changes what an op reads (a constant, another place)
    /// and drops the stores no read needs then, so a read is held against
    /// the stores of a run only where both runs read it: what both programs
    /// read is what a pass kept, and the same for the two, so the same code
    /// reads the same way whichever program it is in.
    fn held(&self, ra: &[EventId], rb: &[EventId]) -> Held {
        let union = |run: &[EventId]| {
            let mut by_place: HashMap<usize, Reads> = HashMap::new();
            let mut marks = Reads::default();
            for &e in run {
                let ev = &self.events[e];
                if ev.mark {
                    marks.add(&ev.pre);
                    continue;
                }
                let r = by_place.entry(self.place_of[e]).or_default();
                r.add(&std::mem::take(&mut marks));
                r.add(&ev.pre);
                r.add(&ev.own);
            }
            by_place
        };
        let (a, b) = (union(ra), union(rb));
        let mut by_place = HashMap::new();
        for (place, x) in &a {
            if let Some(y) = b.get(place) {
                by_place.insert(*place, Reads::both(x, y));
            }
        }
        Held { by_place }
    }

    /// Whether two adjacent stores may swap: bytes apart, and neither's
    /// place reads the other's bytes, but for fold's chain of adds (06
    /// Revision 610), `a += k; b = a + k2` as `b = a + k3; a += k`, where
    /// the later store reads the earlier's place by the first's own sum and
    /// nothing else.
    fn commute(&self, a: &Ent, b: &Ent, held: &Held) -> bool {
        let (ea, eb) = (&self.events[a.e], &self.events[b.e]);
        // Only absolute places swap: a pass reorders those (fold's chain).
        let apart = match (ea.bytes, eb.bytes) {
            (Some((x, xn)), Some((y, yn))) if x < BASED && y < BASED => {
                x + u32::from(xn) <= y || y + u32::from(yn) <= x
            }
            _ => false,
        };
        if !apart {
            return false;
        }
        let (ra, rb) = (held.of(a.place), held.of(b.place));
        if !ra.hits(eb.bytes) && !rb.hits(ea.bytes) {
            return true;
        }
        let chained = |sum: &Ent, reader: &Ent| {
            let (es, er) = (&self.events[sum.e], &self.events[reader.e]);
            let (rs, rr) = (held.of(sum.place), held.of(reader.place));
            es.delta.is_some()
                && er.chain == Some(es.bytes)
                && !rs.any
                && !rr.any
                && !rs.hits(er.bytes)
                && !rr.without(es.bytes).hits(es.bytes)
        };
        chained(a, b) || chained(b, a)
    }

    /// The stores of `run` left when those a later store of its place
    /// overwrites, with no op after it up to the later store reading its
    /// bytes (what a dropped store read counts all the same), are dropped.
    /// A store that is a sum of a constant to its own place, when the one
    /// before it is one or a constant, absorbs it: fold adds a chain's
    /// constants (06 Revision 610) and evaluates a sum on a constant. What
    /// the stores read is what both runs say ([`Graph::held`]).
    fn kept(&self, run: &[EventId], held: &Held) -> Vec<Ent> {
        let mut v: Vec<Ent> = Vec::new();
        // The places of the stores so far, dropped or not.
        let mut seen: Vec<usize> = Vec::new();
        for &e in run {
            let ev = &self.events[e];
            if ev.mark {
                continue;
            }
            let place = self.place_of[e];
            let mut ent = Ent {
                e,
                place,
                delta: ev.delta,
                konst: ev.konst,
                at: seen.len(),
            };
            seen.push(place);
            if let Some(i) = v.iter().rposition(|k| k.place == place) {
                let between = seen[v[i].at + 1..]
                    .iter()
                    .all(|&q| !held.of(q).hits(ev.bytes));
                if between {
                    let old = v.remove(i);
                    Self::absorb(&old, &mut ent);
                }
            }
            v.push(ent);
        }
        v
    }

    /// `ent` takes on what the store `old` it overwrites was: fold's sums
    /// add, a sum on a constant is a constant, and a sum on any other
    /// store (`x += v`) leaves a total the check does not know.
    fn absorb(old: &Ent, ent: &mut Ent) {
        let Some((b, _)) = ent.delta else {
            return;
        };
        match old.delta {
            Some((a, ty)) => ent.delta = Some((ty.wrap(i128::from(a) + i128::from(b)), ty)),
            None => {
                ent.delta = None;
                ent.konst = old.konst;
            }
        }
    }

    /// Whether the run `ra` of the code after is what `rb` of the code
    /// before does: every store of the before code is one of the after's
    /// (a place's stores in order, a sum as the same sum), two the after
    /// code has the other way round are two that may swap, and the after
    /// has no stores of its own but more of a place the before stores
    /// (`live` computes in place what went through a temporary, and
    /// forwarding makes a copy no earlier fact called redundant a store).
    fn same_run(&self, ra: &[EventId], rb: &[EventId]) -> bool {
        let held = self.held(ra, rb);
        let (after, before) = (self.kept(ra, &held), self.kept(rb, &held));
        self.matched(&after, &before, &held)
    }

    fn matched(&self, after: &[Ent], before: &[Ent], held: &Held) -> bool {
        let compatible = |x: &Ent, y: &Ent| {
            x.place == y.place
                && match (x.delta, y.delta) {
                    (Some(p), Some(q)) => p == q,
                    _ => true,
                }
        };
        let mut used = vec![false; after.len()];
        let mut at = Vec::with_capacity(before.len());
        let mut last = 0;
        for b in before {
            // The next of its place after the one before it in the after
            // code's order, when there is one: a store the after code has
            // extra is one the match steps over.
            let found = (last..after.len())
                .chain(0..last)
                .find(|&i| !used[i] && compatible(&after[i], b));
            let Some(i) = found else {
                return false;
            };
            used[i] = true;
            last = i;
            at.push(i);
        }
        let stored: Vec<usize> = before.iter().map(|b| b.place).collect();
        if after
            .iter()
            .zip(&used)
            .any(|(a, &u)| !u && !stored.contains(&a.place))
        {
            return false;
        }
        (0..before.len()).all(|i| {
            (i + 1..before.len())
                .all(|j| at[i] < at[j] || self.commute(&before[i], &before[j], held))
        })
    }

    /// `run` then `tail`.
    fn then(&mut self, run: &[EventId], tail: NodeId) -> NodeId {
        run.iter()
            .rev()
            .fold(tail, |n, &e| self.mk(Node::Seq(e, n)))
    }

    /// Reads `run` through its first store: the stores of `ra` and `rb`
    /// that are stores, as places.
    fn stores(&self, run: &[EventId]) -> Vec<usize> {
        run.iter()
            .filter(|&&e| !self.events[e].mark)
            .map(|&e| self.place_of[e])
            .collect()
    }

    /// The comparison of `after` and `before` as far as it is decided
    /// without a branch's arms: a verdict, or the arms still to compare.
    fn start(&mut self, mut after: NodeId, mut before: NodeId) -> Start {
        loop {
            if after == before {
                return Start::Done(true);
            }
            if let Some(&known) = self.refined.get(&(after, before)) {
                return Start::Done(known);
            }
            let (ra, na) = self.run_of(after);
            let (rb, nb) = self.run_of(before);
            let (x, y) = (self.nodes[na].clone(), self.nodes[nb].clone());
            let same_run = self.same_run(&ra, &rb);
            let verdict = match (x, y) {
                _ if same_run && na == nb => true,
                (Node::Back(p), Node::Back(q)) if same_run => self.same_head(p, q),
                (Node::Seq(e, r), Node::Seq(f, s)) if same_run && e == f => {
                    after = r;
                    before = s;
                    continue;
                }
                // Two branches that agree arm for arm, or one narrowed to
                // the arm fold takes: the stores before it go on into it.
                (x, Node::Branch(b1, b2, known)) => {
                    let alike = match x {
                        Node::Branch(a1, a2, _) if same_run => Some((a1, b1, a2, b2)),
                        _ => None,
                    };
                    // The stores `before` has taken only grow as it goes
                    // down an arm, so a store `after`'s run lacks ends the
                    // search: without this a branch `after` did not take
                    // is searched to its end, along every path.
                    let have = self.stores(&ra);
                    let reachable = self.stores(&rb).iter().all(|p| have.contains(p));
                    let narrow = match known {
                        Some(true) if reachable => Some(self.then(&rb, b1)),
                        Some(false) if reachable => Some(self.then(&rb, b2)),
                        _ => None,
                    };
                    if alike.is_none() && narrow.is_none() {
                        false
                    } else {
                        return Start::Open(Goal {
                            key: (after, before),
                            alike,
                            narrow,
                            stage: 0,
                        });
                    }
                }
                _ => false,
            };
            self.refined.insert((after, before), verdict);
            return Start::Done(verdict);
        }
    }

    /// Whether `after` is what `before` does: the same events in the
    /// same order, a run of stores the same ([`Graph::same_run`]),
    /// through any branch `before` has that `after` has narrowed to the
    /// arm fold takes. Branches nest as deep as a script's tests do, so the
    /// goals wait on a stack of their own.
    pub fn refines(&mut self, after: NodeId, before: NodeId) -> bool {
        let mut stack = vec![match self.start(after, before) {
            Start::Done(v) => return v,
            Start::Open(g) => g,
        }];
        let mut last: Option<bool> = None;
        while let Some(g) = stack.last_mut() {
            let ask = loop {
                match g.stage {
                    0 => match g.alike {
                        Some((a1, b1, ..)) => {
                            g.stage = 1;
                            break Ask::Of(a1, b1);
                        }
                        None => g.stage = 3,
                    },
                    1 => match (last, g.alike) {
                        (Some(true), Some((_, _, a2, b2))) => {
                            g.stage = 2;
                            break Ask::Of(a2, b2);
                        }
                        _ => g.stage = 3,
                    },
                    2 => {
                        if last == Some(true) {
                            break Ask::Done(true);
                        }
                        g.stage = 3;
                    }
                    3 => match g.narrow {
                        Some(p) => {
                            g.stage = 4;
                            break Ask::Of(g.key.0, p);
                        }
                        None => break Ask::Done(false),
                    },
                    _ => break Ask::Done(last == Some(true)),
                }
            };
            match ask {
                Ask::Done(v) => {
                    let g = stack.pop().expect("a goal");
                    self.refined.insert(g.key, v);
                    last = Some(v);
                    if stack.is_empty() {
                        return v;
                    }
                }
                Ask::Of(a, b) => match self.start(a, b) {
                    Start::Done(v) => last = Some(v),
                    Start::Open(g) => {
                        last = None;
                        stack.push(g);
                    }
                },
            }
        }
        unreachable!("the last goal returns")
    }

    fn head(&self, n: NodeId) -> String {
        let (run, rest) = self.run_of(n);
        let stores: Vec<&str> = self
            .kept(&run, &self.held(&run, &run))
            .iter()
            .map(|e| self.events[e.e].key.as_str())
            .collect();
        let rest = match &self.nodes[rest] {
            Node::End(t) => format!("the end of the path ({t})"),
            Node::Seq(e, _) => format!("`{}`", self.events[*e].key),
            Node::Branch(..) => "a branch".to_owned(),
            Node::Back(_) => "a jump back into a loop".to_owned(),
        };
        if stores.is_empty() {
            rest
        } else {
            format!("the stores [{}], then {rest}", stores.join("; "))
        }
    }

    /// The first place `after` fails to be what `before` does.
    pub fn diverge(&mut self, mut after: NodeId, mut before: NodeId) -> Divergence {
        let mut at = 0;
        loop {
            let (ra, na) = self.run_of(after);
            let (rb, nb) = self.run_of(before);
            let same_run = self.same_run(&ra, &rb);
            if same_run {
                at += self.stores(&ra).len();
                match (self.nodes[na].clone(), self.nodes[nb].clone()) {
                    (Node::Seq(e, r), Node::Seq(f, s)) if e == f => {
                        at += 1;
                        after = r;
                        before = s;
                        continue;
                    }
                    (Node::Branch(a1, a2, _), Node::Branch(b1, b2, _)) => {
                        if !self.refines(a1, b1) {
                            after = a1;
                            before = b1;
                        } else {
                            after = a2;
                            before = b2;
                        }
                        continue;
                    }
                    // The after path takes an arm `before` has: the one
                    // fold takes, or else the first.
                    (_, Node::Branch(b1, b2, known)) => {
                        before = if known == Some(false) { b2 } else { b1 };
                        after = na;
                        continue;
                    }
                    _ => {}
                }
            } else if let Node::Branch(b1, b2, known) = self.nodes[nb].clone() {
                before = self.then(&rb, if known == Some(false) { b2 } else { b1 });
                continue;
            }
            return Divergence {
                at,
                before: self.head(before),
                after: self.head(after),
            };
        }
    }
}
