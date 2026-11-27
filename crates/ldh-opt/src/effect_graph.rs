//! The effect check's normal form of a unit's code (effects.rs): the
//! events along each path of the code, as a shared graph, with calls
//! expanded, so two programs' code compares by node.
//!
//! A node is an event followed by the rest, a branch, or the end of a
//! path (a terminator that leaves the block's code: a wait, an end, a
//! `goto` of a scene, a loop's step; the blocks it names are compared as
//! roots of their own). A jump that closes a loop is a [`Node::Back`],
//! which does not say which block: a loop's shape is checked only as far
//! as its events.
//!
//! What the passes may do to the paths, and what the comparison allows
//! ([`Graph::refines`]):
//!
//! - split a block at a call, or splice a callee into it: paths are the
//!   same (blocks are walked through `goto`, calls through their callees);
//! - drop a branch whose test they know: the after path is one arm of the
//!   before branch;
//! - swap two adjacent stores of a block whose bytes are apart (folding a
//!   chain of adds does), or store a place twice in a row where the
//!   program stored it once (a value computed into a temporary then
//!   copied to its place, computed in the place instead: `live`'s
//!   coalescing): each run of plain stores, wherever the blocks it crosses
//!   begin and end, is compared as the last store of each place, sorted
//!   ([`Graph::normal`]).

use std::collections::{HashMap, HashSet};

use ldh_ir::lir::{Block, BlockId, Op, Program, Term};

use crate::effect_form::{Ctx, Event, event, term_key};
use crate::forward::Facts;

pub(crate) type NodeId = usize;
type EventId = usize;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Node {
    End(String),
    Seq(EventId, NodeId),
    Branch(NodeId, NodeId),
    Back,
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
    events: Vec<Event>,
    event_ix: HashMap<String, EventId>,
    refined: HashMap<(NodeId, NodeId), bool>,
}

/// Where two paths part.
pub(crate) struct Divergence {
    /// How many events they share first.
    pub at: usize,
    pub before: String,
    pub after: String,
}

impl Graph {
    fn mk(&mut self, n: Node) -> NodeId {
        if let Some(&id) = self.index.get(&n) {
            return id;
        }
        let id = self.nodes.len();
        self.nodes.push(n.clone());
        self.index.insert(n, id);
        id
    }

    fn event(&mut self, e: Event) -> EventId {
        if let Some(&id) = self.event_ix.get(&e.key) {
            return id;
        }
        let id = self.events.len();
        self.event_ix.insert(e.key.clone(), id);
        self.events.push(e);
        id
    }

    /// The plain stores `n` starts with, and the node after them.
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

    /// A run of plain stores in the form the passes' rewrites agree on: a
    /// store a later one in the run overwrites dropped (no event lies
    /// between to see it; a place through a pointer is the same place by
    /// its text, so a pointer moved between two such stores is a blind
    /// spot), and those left of bytes apart in the order of their text.
    fn normal(&self, run: &[EventId]) -> Vec<EventId> {
        let mut v: Vec<EventId> = Vec::new();
        for (i, &e) in run.iter().enumerate() {
            if self.events[e].plain && run[i + 1..].contains(&e) {
                continue;
            }
            v.push(e);
        }
        for i in 1..v.len() {
            let mut j = i;
            while j > 0 {
                let (a, b) = (&self.events[v[j - 1]], &self.events[v[j]]);
                if !(a.commutes(b) && b.key < a.key) {
                    break;
                }
                v.swap(j - 1, j);
                j -= 1;
            }
        }
        v
    }

    /// `run` then `tail`.
    fn then(&mut self, run: &[EventId], tail: NodeId) -> NodeId {
        run.iter()
            .rev()
            .fold(tail, |n, &e| self.mk(Node::Seq(e, n)))
    }

    /// Whether `after` is what `before` does: the same events in the
    /// same order, a run of stores in the same form ([`Graph::normal`]),
    /// through any branch `before` has that `after` has narrowed to one
    /// of its arms.
    pub fn refines(&mut self, mut after: NodeId, mut before: NodeId) -> bool {
        loop {
            if after == before {
                return true;
            }
            if let Some(&known) = self.refined.get(&(after, before)) {
                return known;
            }
            let (ra, na) = self.run_of(after);
            let (rb, nb) = self.run_of(before);
            let (x, y) = (self.nodes[na].clone(), self.nodes[nb].clone());
            let same_run = self.normal(&ra) == self.normal(&rb);
            let verdict = match (x, y) {
                _ if same_run && na == nb => true,
                (Node::Seq(e, r), Node::Seq(f, s)) if same_run && e == f => {
                    after = r;
                    before = s;
                    continue;
                }
                // Two branches that agree arm for arm, or a narrowed one:
                // the stores before it go on into one arm's.
                (x, Node::Branch(b1, b2)) => {
                    let alike = match x {
                        Node::Branch(a1, a2) if same_run => {
                            self.refines(a1, b1) && self.refines(a2, b2)
                        }
                        _ => false,
                    };
                    // The stores `before` has taken only grow as it goes
                    // down an arm, so a store `after`'s run lacks ends the
                    // search: without this a branch `after` did not take
                    // is searched to its end, along every path.
                    let reachable = rb.iter().all(|e| ra.contains(e));
                    alike
                        || reachable && {
                            let (p1, p2) = (self.then(&rb, b1), self.then(&rb, b2));
                            self.refines(after, p1) || self.refines(after, p2)
                        }
                }
                _ => false,
            };
            self.refined.insert((after, before), verdict);
            return verdict;
        }
    }

    fn head(&self, n: NodeId) -> String {
        let (run, rest) = self.run_of(n);
        let stores: Vec<&str> = self
            .normal(&run)
            .iter()
            .map(|&e| self.events[e].key.as_str())
            .collect();
        let rest = match &self.nodes[rest] {
            Node::End(t) => format!("the end of the path ({t})"),
            Node::Seq(e, _) => format!("`{}`", self.events[*e].key),
            Node::Branch(..) => "a branch".to_owned(),
            Node::Back => "a jump back into the code being walked".to_owned(),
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
            let same_run = self.normal(&ra) == self.normal(&rb);
            if same_run {
                at += ra.len();
                match (self.nodes[na].clone(), self.nodes[nb].clone()) {
                    (Node::Seq(e, r), Node::Seq(f, s)) if e == f => {
                        at += 1;
                        after = r;
                        before = s;
                        continue;
                    }
                    (Node::Branch(a1, a2), Node::Branch(b1, b2)) => {
                        if !self.refines(a1, b1) {
                            after = a1;
                            before = b1;
                        } else {
                            after = a2;
                            before = b2;
                        }
                        continue;
                    }
                    // The after path takes an arm `before` has: the first
                    // one, which comes nearest.
                    (_, Node::Branch(b1, _)) => {
                        before = b1;
                        after = na;
                        continue;
                    }
                    _ => {}
                }
            } else if let Node::Branch(b1, _) = self.nodes[nb].clone() {
                before = self.then(&rb, b1);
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

/// The most blocks (with their continuations) one root may walk.
const WORK: usize = 200_000;

/// The deepest a callee's single block is spliced into the walk.
const SPLICE_DEPTH: usize = 64;

type Key = (Unit, BlockId, Option<NodeId>);

enum Item {
    Event(EventId),
    Call(usize),
}

/// The retreating edges of `blocks`' graph, by a walk from the entry and
/// then from each block not yet reached: the jumps that close a loop. The
/// rest of the edges form no cycle, so a node is its block's events and
/// what its other edges lead to, however it is reached.
fn retreating(blocks: &[Block], entry: BlockId) -> HashSet<(BlockId, BlockId)> {
    fn edges(b: &Block) -> Vec<BlockId> {
        match &b.term {
            Term::Goto(t) => vec![*t],
            Term::If {
                then, otherwise, ..
            } => vec![*then, *otherwise],
            _ => Vec::new(),
        }
    }
    #[derive(Clone, Copy, PartialEq)]
    enum Colour {
        White,
        Grey,
        Black,
    }
    let mut colour = vec![Colour::White; blocks.len()];
    let mut back = HashSet::new();
    for start in std::iter::once(entry).chain(0..blocks.len()) {
        if start >= blocks.len() || colour[start] != Colour::White {
            continue;
        }
        colour[start] = Colour::Grey;
        let mut stack = vec![(start, edges(&blocks[start]), 0)];
        while let Some((b, out, i)) = stack.last_mut() {
            let b = *b;
            let Some(&next) = out.get(*i) else {
                colour[b] = Colour::Black;
                stack.pop();
                continue;
            };
            *i += 1;
            match colour.get(next) {
                Some(Colour::White) => {
                    colour[next] = Colour::Grey;
                    stack.push((next, edges(&blocks[next]), 0));
                }
                Some(Colour::Grey) => {
                    back.insert((b, next));
                }
                _ => {}
            }
        }
    }
    back
}

/// Walks one program's code into a [`Graph`], the unit's base and the
/// program's facts as the [`Ctx`] says.
pub(crate) struct Builder<'a> {
    pub g: &'a mut Graph,
    pub p: &'a Program,
    pub ctx: Ctx<'a>,
    memo: HashMap<Key, NodeId>,
    loops: HashMap<Unit, HashSet<(BlockId, BlockId)>>,
    work: usize,
}

impl<'a> Builder<'a> {
    pub fn new(g: &'a mut Graph, p: &'a Program, ctx: Ctx<'a>) -> Builder<'a> {
        Builder {
            g,
            p,
            ctx,
            memo: HashMap::new(),
            loops: HashMap::new(),
            work: 0,
        }
    }

    /// Block `b` of `unit` as a path's start, its `return`s leaving the
    /// unit.
    pub fn root(&mut self, unit: Unit, b: BlockId) -> Result<NodeId, Fail> {
        self.work = 0;
        self.block(unit, b, None)
    }

    fn blocks(&self, unit: Unit) -> &'a [Block] {
        match unit {
            Unit::Script(s) => &self.p.scripts[s].blocks,
            Unit::Routine(r) => &self.p.routines[r].blocks,
        }
    }

    /// The jump from block `from` to `to` of `unit`: a loop's closing, or
    /// the block there run before `cont`.
    fn jump(
        &mut self,
        unit: Unit,
        from: BlockId,
        to: BlockId,
        cont: Option<NodeId>,
    ) -> Result<NodeId, Fail> {
        if !self.loops.contains_key(&unit) {
            let entry = match unit {
                Unit::Script(s) => self.p.scripts[s].entry,
                Unit::Routine(r) => self.p.routines[r].entry,
            };
            self.loops
                .insert(unit, retreating(self.blocks(unit), entry));
        }
        if self.loops[&unit].contains(&(from, to)) {
            return Ok(self.g.mk(Node::Back));
        }
        self.block(unit, to, cont)
    }

    /// The node for block `b` run before `cont`.
    fn block(&mut self, unit: Unit, b: BlockId, cont: Option<NodeId>) -> Result<NodeId, Fail> {
        let key = (unit, b, cont);
        if let Some(&n) = self.memo.get(&key) {
            return Ok(n);
        }
        if b >= self.blocks(unit).len() {
            return Err(Fail::Dangling(format!("a jump to block {b} of {unit:?}")));
        }
        self.work += 1;
        if self.work > WORK {
            return Err(Fail::TooBig);
        }
        let node = self.build(unit, b, cont)?;
        self.memo.insert(key, node);
        Ok(node)
    }

    fn build(&mut self, unit: Unit, b: BlockId, cont: Option<NodeId>) -> Result<NodeId, Fail> {
        let block = &self.blocks(unit)[b];
        let mut facts = Facts::default();
        let mut items = Vec::new();
        self.scan(&block.ops, &mut facts, &mut items, 0)?;
        let mut node = match &block.term {
            Term::Goto(t) => self.jump(unit, b, *t, cont)?,
            Term::If {
                then, otherwise, ..
            } => {
                let a = self.jump(unit, b, *then, cont)?;
                let c = self.jump(unit, b, *otherwise, cont)?;
                self.g.mk(Node::Branch(a, c))
            }
            Term::Return => match cont {
                Some(n) => n,
                None => self.g.mk(Node::End("return".to_owned())),
            },
            t => self.g.mk(Node::End(term_key(t))),
        };
        for item in items.into_iter().rev() {
            match item {
                Item::Event(e) => node = self.g.mk(Node::Seq(e, node)),
                Item::Call(r) => {
                    let entry = self.p.routines[r].entry;
                    node = self.block(Unit::Routine(r), entry, Some(node))?;
                }
            }
        }
        Ok(node)
    }

    /// `ops`' events and calls, in order. A call to a routine of one
    /// block is spliced where it stands, with what the block knows going
    /// on through it, as inlining splices it: the forwarding that follows
    /// reads the callee's places by what the caller stored.
    fn scan(
        &mut self,
        ops: &[Op],
        facts: &mut Facts,
        items: &mut Vec<Item>,
        depth: usize,
    ) -> Result<(), Fail> {
        for op in ops {
            if let Op::Call { routine, .. } = op {
                let Some(callee) = self.p.routines.get(*routine) else {
                    return Err(Fail::Dangling(format!("a call of routine {routine}")));
                };
                if let [only] = callee.blocks.as_slice()
                    && self.ctx.splice.get(*routine).copied().unwrap_or(false)
                    && only.term == Term::Return
                    && depth < SPLICE_DEPTH
                {
                    self.scan(&only.ops, facts, items, depth + 1)?;
                } else {
                    items.push(Item::Call(*routine));
                    *facts = Facts::default();
                }
                continue;
            }
            if let Some(e) = event(op, &self.ctx, facts) {
                let id = self.g.event(e);
                items.push(Item::Event(id));
            }
            facts.advance(op, self.ctx.private);
        }
        Ok(())
    }
}
