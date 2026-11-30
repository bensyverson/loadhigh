//! The effect check's walk (effect_graph.rs): one program's code read
//! into the shared [`Graph`], block by block with a stack of its own, the
//! unit's base and the program's facts as the [`Ctx`] says. Each op's events
//! come from [`crate::effect_form`], with what the ops between them read.

use std::collections::{HashMap, HashSet};

use ldh_ir::lir::{Block, BlockId, Op, Program, Term};

use crate::effect_form::{Ctx, Reads, event, reads, term_key, term_reads};
use crate::effect_graph::{EventId, Fail, Graph, Node, NodeId, Sig, Unit};
use crate::forward::Facts;

/// The most blocks (with their continuations) one root may walk.
const WORK: usize = 200_000;

/// The deepest a callee's single block is spliced into the walk.
const SPLICE_DEPTH: usize = 64;

type Key = (Unit, BlockId, Option<NodeId>);

enum Item {
    Event(EventId),
    Call(usize),
}

/// A block being walked: its ops' items, and where it has got to.
struct Frame {
    key: Key,
    items: Vec<Item>,
    /// What the ops after the last event read.
    tail: Reads,
    /// The arm fold takes at this block's test, on the before side.
    takes: Option<bool>,
    /// The node the items so far lead to, once the terminator's is made.
    node: Option<NodeId>,
    /// How many items are still to be put in front of it.
    rest: usize,
}

enum Step {
    Need(Key),
    Done(NodeId),
}

enum Dep {
    Ready(NodeId),
    Need(Key),
}

/// The arm fold takes at each block's test in the program before the pass,
/// by unit: whether it is a script, and its name.
pub(crate) type Arms<'a> = HashMap<(bool, &'a str), Vec<Option<bool>>>;

/// Where the walk goes on from block `b`: a test's arm first, then the
/// other, which fold never takes (`arm`).
fn edges(b: &Block, arm: Option<bool>) -> (Vec<BlockId>, Option<BlockId>) {
    match &b.term {
        Term::Goto(t) => (vec![*t], None),
        Term::If {
            then, otherwise, ..
        } => match arm {
            Some(true) if then != otherwise => (vec![*then], Some(*otherwise)),
            Some(false) if then != otherwise => (vec![*otherwise], Some(*then)),
            _ => (vec![*then, *otherwise], None),
        },
        _ => (Vec::new(), None),
    }
}

/// The retreating edges of `blocks`' graph, by a walk from the entry and
/// then from each block not yet reached: the jumps that close a loop. The
/// rest of the edges form no cycle, so a node is its block's events and
/// what its other edges lead to, however it is reached. The arms fold never
/// takes (`arms`, from the program before the pass) are left out of the
/// walk, and one retreats only if it closes a cycle with the rest: folding
/// a test removes such an arm, and must not move which jump closes a loop
/// that is left (a `for` over a pool, which the walk stops at, can leave a
/// dead arm the only way round).
fn retreating(
    blocks: &[Block],
    entry: BlockId,
    arms: &[Option<bool>],
) -> HashSet<(BlockId, BlockId)> {
    let arm = |b: BlockId| arms.get(b).copied().flatten();
    let mut live: Vec<Vec<BlockId>> = (0..blocks.len())
        .map(|b| edges(&blocks[b], arm(b)).0)
        .collect();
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
        let mut stack = vec![(start, 0)];
        while let Some((b, i)) = stack.last_mut() {
            let b = *b;
            let Some(&next) = live[b].get(*i) else {
                colour[b] = Colour::Black;
                stack.pop();
                continue;
            };
            *i += 1;
            match colour.get(next) {
                Some(Colour::White) => {
                    colour[next] = Colour::Grey;
                    stack.push((next, 0));
                }
                Some(Colour::Grey) => {
                    back.insert((b, next));
                }
                _ => {}
            }
        }
    }
    for (b, out) in live.iter_mut().enumerate() {
        out.retain(|&t| !back.contains(&(b, t)));
    }
    for b in 0..blocks.len() {
        let Some(dead) = edges(&blocks[b], arm(b)).1 else {
            continue;
        };
        if reaches(&live, dead, b) {
            back.insert((b, dead));
        } else {
            live[b].push(dead);
        }
    }
    back
}

/// Whether `to` is reached from `from` along `edges`.
fn reaches(edges: &[Vec<BlockId>], from: BlockId, to: BlockId) -> bool {
    let mut seen = vec![false; edges.len()];
    let mut work = vec![from];
    while let Some(b) = work.pop() {
        if b == to {
            return true;
        }
        if b < edges.len() && !std::mem::replace(&mut seen[b], true) {
            work.extend(&edges[b]);
        }
    }
    false
}

/// Walks one program's code into a [`Graph`], the unit's base and the
/// program's facts as the [`Ctx`] says.
pub(crate) struct Builder<'a> {
    pub g: &'a mut Graph,
    pub p: &'a Program,
    pub ctx: Ctx<'a>,
    memo: HashMap<Key, NodeId>,
    loops: HashMap<Unit, HashSet<(BlockId, BlockId)>>,
    taken: HashMap<(Unit, BlockId), Option<bool>>,
    heads: HashMap<(Unit, BlockId), usize>,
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
            taken: HashMap::new(),
            heads: HashMap::new(),
            work: 0,
        }
    }

    /// Block `b` of `unit` as a path's start, its `return`s leaving the
    /// unit.
    pub fn root(&mut self, unit: Unit, b: BlockId) -> Result<NodeId, Fail> {
        self.work = 0;
        let root = (unit, b, None);
        if let Some(&n) = self.memo.get(&root) {
            return Ok(n);
        }
        let mut stack = vec![self.open(root)?];
        loop {
            let top = stack.last_mut().expect("a frame");
            match self.step(top)? {
                Step::Need(key) => {
                    let frame = self.open(key)?;
                    stack.push(frame);
                }
                Step::Done(node) => {
                    let done = stack.pop().expect("a frame");
                    self.memo.insert(done.key, node);
                    if stack.is_empty() {
                        return Ok(node);
                    }
                }
            }
        }
    }

    fn blocks(&self, unit: Unit) -> &'a [Block] {
        match unit {
            Unit::Script(s) => &self.p.scripts[s].blocks,
            Unit::Routine(r) => &self.p.routines[r].blocks,
        }
    }

    /// What the jump from block `from` to `to` of `unit` leads to: a
    /// loop's closing, the block there run before `cont` when it is
    /// walked, or that block's key when it is not yet.
    fn dep(
        &mut self,
        unit: Unit,
        from: BlockId,
        to: BlockId,
        cont: Option<NodeId>,
    ) -> Result<Dep, Fail> {
        if !self.loops.contains_key(&unit) {
            let entry = match unit {
                Unit::Script(s) => self.p.scripts[s].entry,
                Unit::Routine(r) => self.p.routines[r].entry,
            };
            let name = match unit {
                Unit::Script(s) => (true, self.p.scripts[s].name.as_str()),
                Unit::Routine(r) => (false, self.p.routines[r].name.as_str()),
            };
            let arms = self.ctx.arms.get(&name).map_or(&[][..], Vec::as_slice);
            self.loops
                .insert(unit, retreating(self.blocks(unit), entry, arms));
        }
        if self.loops[&unit].contains(&(from, to)) {
            let head = self.head(unit, to)?;
            return Ok(Dep::Ready(self.g.mk(Node::Back(head))));
        }
        let key = (unit, to, cont);
        Ok(match self.memo.get(&key) {
            Some(&n) => Dep::Ready(n),
            None => Dep::Need(key),
        })
    }

    /// What the loop head `b` of `unit` does first ([`Sig`]).
    fn head(&mut self, unit: Unit, b: BlockId) -> Result<usize, Fail> {
        const EVENTS: usize = 16;
        const BLOCKS: usize = 32;
        if let Some(&h) = self.heads.get(&(unit, b)) {
            return Ok(h);
        }
        let mut segs: Vec<Vec<usize>> = Vec::new();
        // The stores since the last event, which a pass may reorder, merge
        // and drop: a set.
        let mut run: Vec<usize> = Vec::new();
        let mut count = 0;
        let mut open = true;
        let mut at = b;
        'walk: for _ in 0..BLOCKS {
            let Some(block) = self.blocks(unit).get(at) else {
                return Err(Fail::Dangling(format!("a jump to block {at} of {unit:?}")));
            };
            let mut items = Vec::new();
            self.scan(
                &block.ops,
                &mut Facts::default(),
                &mut items,
                &mut Reads::default(),
                0,
            )?;
            for item in items {
                match item {
                    Item::Event(e) if self.g.events[e].mark => continue,
                    Item::Event(e) if self.g.events[e].plain => {
                        let place = self.g.place_of[e];
                        if !run.contains(&place) {
                            run.push(place);
                        }
                    }
                    Item::Event(e) => {
                        if !run.is_empty() {
                            run.sort_unstable();
                            segs.push(std::mem::take(&mut run));
                        }
                        segs.push(vec![self.g.place_of[e]]);
                    }
                    Item::Call(_) => break 'walk,
                }
                count += 1;
                if count >= EVENTS {
                    break 'walk;
                }
            }
            match &block.term {
                Term::Goto(t) => at = *t,
                Term::If { .. } | Term::Return => break,
                t => {
                    if !run.is_empty() {
                        run.sort_unstable();
                        segs.push(std::mem::take(&mut run));
                    }
                    segs.push(vec![self.g.place(&term_key(t))]);
                    open = false;
                    break;
                }
            }
        }
        if !run.is_empty() {
            run.sort_unstable();
            segs.push(run);
        }
        let h = self.g.sig(Sig { segs, open });
        self.heads.insert((unit, b), h);
        Ok(h)
    }

    /// The arm fold takes at block `b`'s test, when it knows it, as fold
    /// reads the block with the facts of the code before the pass.
    fn takes(&mut self, unit: Unit, b: BlockId) -> Option<bool> {
        if !self.ctx.justify {
            return None;
        }
        if let Some(&t) = self.taken.get(&(unit, b)) {
            return t;
        }
        let t = crate::fold::takes(&self.blocks(unit)[b], self.ctx.known[0], self.ctx.private);
        self.taken.insert((unit, b), t);
        t
    }

    /// A frame for block `key.1`, its ops scanned.
    fn open(&mut self, key: Key) -> Result<Frame, Fail> {
        let (unit, b, _) = key;
        if b >= self.blocks(unit).len() {
            return Err(Fail::Dangling(format!("a jump to block {b} of {unit:?}")));
        }
        self.work += 1;
        if self.work > WORK {
            return Err(Fail::TooBig);
        }
        let block = &self.blocks(unit)[b];
        let mut facts = Facts::default();
        let mut items = Vec::new();
        let mut pending = Reads::default();
        self.scan(&block.ops, &mut facts, &mut items, &mut pending, 0)?;
        // A test reads its operands where the code before it stops, and
        // what is read goes on into both arms.
        pending.add(&term_reads(&block.term, &self.ctx, &facts));
        let rest = items.len();
        Ok(Frame {
            key,
            items,
            tail: pending,
            takes: if matches!(block.term, Term::If { .. }) {
                self.takes(unit, b)
            } else {
                None
            },
            node: None,
            rest,
        })
    }

    /// Advances `f` as far as the blocks it needs are walked: its node, or
    /// the key of the block it waits for.
    fn step(&mut self, f: &mut Frame) -> Result<Step, Fail> {
        let (unit, b, cont) = f.key;
        let mut node = match f.node {
            Some(n) => n,
            None => {
                let block = &self.blocks(unit)[b];
                let mut goes_on = false;
                let node = match &block.term {
                    Term::Goto(t) => {
                        goes_on = true;
                        match self.dep(unit, b, *t, cont)? {
                            Dep::Ready(n) => n,
                            Dep::Need(k) => return Ok(Step::Need(k)),
                        }
                    }
                    Term::If {
                        then, otherwise, ..
                    } => {
                        let a = match self.dep(unit, b, *then, cont)? {
                            Dep::Ready(n) => n,
                            Dep::Need(k) => return Ok(Step::Need(k)),
                        };
                        let c = match self.dep(unit, b, *otherwise, cont)? {
                            Dep::Ready(n) => n,
                            Dep::Need(k) => return Ok(Step::Need(k)),
                        };
                        // What the last ops read is read before either arm.
                        let (a, c) = if f.tail.is_empty() {
                            (a, c)
                        } else {
                            let m = self.g.mark(std::mem::take(&mut f.tail));
                            (self.g.mk(Node::Seq(m, a)), self.g.mk(Node::Seq(m, c)))
                        };
                        self.g.mk(Node::Branch(a, c, f.takes))
                    }
                    Term::Return => match cont {
                        Some(n) => {
                            goes_on = true;
                            n
                        }
                        None => self.g.mk(Node::End("return".to_owned())),
                    },
                    t => self.g.mk(Node::End(term_key(t))),
                };
                // What the last ops read is read before whatever the code
                // goes on with.
                if goes_on && !f.tail.is_empty() {
                    let m = self.g.mark(std::mem::take(&mut f.tail));
                    self.g.mk(Node::Seq(m, node))
                } else {
                    node
                }
            }
        };
        while f.rest > 0 {
            match f.items[f.rest - 1] {
                Item::Event(e) => node = self.g.mk(Node::Seq(e, node)),
                Item::Call(r) => {
                    let entry = self.p.routines[r].entry;
                    let key = (Unit::Routine(r), entry, Some(node));
                    match self.memo.get(&key) {
                        Some(&n) => node = n,
                        None => {
                            f.node = Some(node);
                            return Ok(Step::Need(key));
                        }
                    }
                }
            }
            f.rest -= 1;
        }
        Ok(Step::Done(node))
    }

    /// `ops`' events and calls, in order, with what the ops between events
    /// read gathered in `pending`. A call to a routine of one block is
    /// spliced where it stands, with what the block knows going on through
    /// it, as inlining splices it: the forwarding that follows reads the
    /// callee's places by what the caller stored.
    fn scan(
        &mut self,
        ops: &[Op],
        facts: &mut Facts,
        items: &mut Vec<Item>,
        pending: &mut Reads,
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
                    self.scan(&only.ops, facts, items, pending, depth + 1)?;
                } else {
                    if !pending.is_empty() {
                        let m = self.g.mark(std::mem::take(pending));
                        items.push(Item::Event(m));
                    }
                    items.push(Item::Call(*routine));
                    *facts = Facts::default();
                }
                continue;
            }
            match event(op, &self.ctx, facts, pending) {
                Some(e) => {
                    // A run ends at an event that is no store, and what
                    // came before it can no longer be seen by a store
                    // after.
                    *pending = Reads::default();
                    let id = self.g.event(e);
                    items.push(Item::Event(id));
                }
                None => pending.add(&reads(op, &self.ctx, facts, None)),
            }
            facts.advance(op, self.ctx.private);
        }
        Ok(())
    }
}
