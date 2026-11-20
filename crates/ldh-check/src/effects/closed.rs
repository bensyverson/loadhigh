//! A body's closed writes and reads, shared with its callers' (closure.rs):
//! each set holds its body's own targets and, by reference, each callee's
//! closed set, so closing a chain of n callables costs n, not n²/2 (leaf
//! `J5Ak0Y`; rv111_probes.rs ▸ prerelease_timing_rv111_fn_chain_is_linear).
//!
//! Read as a list, a set is what the closure once copied: its own targets
//! as recorded (a callable's own `inout` parameters' `Param` included),
//! then each part's in call order, each target once, at its first place,
//! a part's own `Param` targets left out (a callee's parameter writes are
//! its caller's `&place` events), and a write reached through a part at
//! that part's call node.
//!
//! A callee's list, as its callers read it, is built the first time a
//! rule reads a set that reaches it, from its own callees' lists, and kept:
//! a read costs what the old copy cost, but only for the sets some rule
//! reads (most are never read past their waits), and a chain whose bodies
//! repeat one target costs its length once, not at every read (review
//! verc8a's and rv96's chains, which a walk of every reached set made
//! quadratic). Each side (writes or reads, every target or actors' fields
//! alone) keeps its own list, so a rule asking for fields never builds the
//! globals.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, OnceLock};

use super::facts::Target;
use crate::program::NodeKey;

/// One callee's closed set, reached at a call.
pub(crate) struct Part {
    /// The call's node: where the caller's facts place a write the callee
    /// makes.
    pub at: NodeKey,
    pub set: Closed,
}

/// How many sides a set keeps a list for ([`Side::index`]).
const SIDES: usize = 4;

#[derive(Default)]
struct Node {
    writes: Vec<(Target, NodeKey)>,
    reads: Vec<Target>,
    parts: Vec<Part>,
    /// Whether the set, read as a callee's, holds any write or read: one of
    /// its own other than a `Param`, or a part's; and any of an actor's or
    /// a protocol's field. A read skips a part that holds none of what it
    /// reads.
    any_write: bool,
    any_read: bool,
    any_field_write: bool,
    any_field_read: bool,
    /// Each side's list as a caller reads it, once built.
    lists: [OnceLock<Vec<Target>>; SIDES],
}

/// Drops the parts a set alone holds without recursion: the sets nest as
/// deep as the longest call chain.
impl Drop for Node {
    fn drop(&mut self) {
        let mut work = std::mem::take(&mut self.parts);
        while let Some(Part {
            set: Closed(set), ..
        }) = work.pop()
        {
            if let Ok(mut n) = Arc::try_unwrap(set) {
                work.append(&mut n.parts);
            }
        }
    }
}

/// A closed set of writes and reads (the module's rules).
#[derive(Clone, Default)]
pub(crate) struct Closed(Arc<Node>);

/// Whether `t` is a field of an actor, through its kind or a protocol:
/// the places an actor argument can overlap (by_value.rs ▸ actor_overlap).
fn is_field(t: &Target) -> bool {
    matches!(t, Target::Field { .. } | Target::ProtocolField { .. })
}

impl Closed {
    /// The set of a body whose own writes and reads are these, and whose
    /// callees' closed sets are `parts`, in call order.
    pub fn new(writes: Vec<(Target, NodeKey)>, reads: Vec<Target>, parts: Vec<Part>) -> Self {
        let mine = |t: &Target| !matches!(t, Target::Param(_));
        let any = |own: bool, of: fn(&Node) -> bool| own || parts.iter().any(|p| of(&p.set.0));
        let any_write = any(writes.iter().any(|(t, _)| mine(t)), |n| n.any_write);
        let any_read = any(reads.iter().any(mine), |n| n.any_read);
        let any_field_write = any(writes.iter().any(|(t, _)| is_field(t)), |n| {
            n.any_field_write
        });
        let any_field_read = any(reads.iter().any(is_field), |n| n.any_field_read);
        let parts = parts
            .into_iter()
            .filter(|p| p.set.0.any_write || p.set.0.any_read)
            .collect();
        Closed(Arc::new(Node {
            writes,
            reads,
            parts,
            any_write,
            any_read,
            any_field_write,
            any_field_read,
            lists: Default::default(),
        }))
    }

    /// Every write, with the node of its first write here or of the call
    /// that reaches it.
    pub fn writes(&self) -> impl Iterator<Item = (&Target, NodeKey)> {
        Read::new(&self.0, Side::WRITES).map(|(t, k)| (t, k.expect("a write's node")))
    }

    /// Every read, in first-read order.
    pub fn reads(&self) -> impl Iterator<Item = &Target> {
        Read::new(&self.0, Side::READS).map(|(t, _)| t)
    }

    /// [`Closed::writes`] of actors' fields alone, never building a
    /// callee's list of anything else.
    pub fn field_writes(&self) -> impl Iterator<Item = &Target> {
        Read::new(&self.0, Side::FIELD_WRITES).map(|(t, _)| t)
    }

    /// [`Closed::reads`] of actors' fields alone.
    pub fn field_reads(&self) -> impl Iterator<Item = &Target> {
        Read::new(&self.0, Side::FIELD_READS).map(|(t, _)| t)
    }

    /// Whether the set writes anything but its own `inout` parameters, in
    /// time independent of what it reaches.
    pub fn writes_beyond_params(&self) -> bool {
        self.0.any_write
    }

    /// Whether the set reads anything but its own `inout` parameters, in
    /// time independent of what it reaches.
    pub fn reads_beyond_params(&self) -> bool {
        self.0.any_read
    }

    /// Whether [`Closed::field_writes`] holds a target `pred` takes,
    /// judging each set it reaches once per `memo`: a question asked of
    /// every callee of a chain costs the chain's length, where reading
    /// each callee's list would cost its square.
    pub fn any_field_write(&self, pred: &dyn Fn(&Target) -> bool, memo: &mut Memo) -> bool {
        any_entry(&self.0, Side::FIELD_WRITES, pred, memo)
    }

    /// [`Closed::any_field_write`] of [`Closed::field_reads`].
    pub fn any_field_read(&self, pred: &dyn Fn(&Target) -> bool, memo: &mut Memo) -> bool {
        any_entry(&self.0, Side::FIELD_READS, pred, memo)
    }
}

/// Each set's answer to one question ([`Closed::any_field_write`]), by
/// the set's identity; a memo serves one question only.
pub(crate) type Memo = HashMap<usize, bool>;

fn identity(n: &Node) -> usize {
    std::ptr::from_ref(n) as usize
}

/// Whether `root`'s list of side `side` holds a target `pred` takes, from
/// its own entries and its parts', each set judged once into `memo`,
/// without recursion: the sets nest as deep as the longest call chain,
/// and never hold themselves (a set is made from finished parts).
fn any_entry(root: &Node, side: Side, pred: &dyn Fn(&Target) -> bool, memo: &mut Memo) -> bool {
    let mut stack = vec![(root, false)];
    while let Some((n, opened)) = stack.pop() {
        let id = identity(n);
        if memo.contains_key(&id) {
            continue;
        }
        if !side.any(n) {
            memo.insert(id, false);
            continue;
        }
        if opened {
            let any = side
                .parts(n)
                .any(|p| memo.get(&identity(&p.set.0)).copied().unwrap_or(false));
            memo.insert(id, any);
            continue;
        }
        let own = (0..side.len(n)).any(|i| {
            let t = side.entry(n, i).0;
            side.keeps(t) && pred(t)
        });
        if own {
            memo.insert(id, true);
            continue;
        }
        stack.push((n, true));
        stack.extend(
            side.parts(n)
                .map(|p| (&*p.set.0, false))
                .filter(|(c, _)| !memo.contains_key(&identity(c))),
        );
    }
    memo.get(&identity(root)).copied().unwrap_or(false)
}

/// Which entries a read takes: the writes or the reads, every target or
/// actors' fields alone.
#[derive(Clone, Copy)]
struct Side {
    write: bool,
    fields: bool,
}

impl Side {
    const WRITES: Side = Side {
        write: true,
        fields: false,
    };
    const READS: Side = Side {
        write: false,
        fields: false,
    };
    const FIELD_WRITES: Side = Side {
        write: true,
        fields: true,
    };
    const FIELD_READS: Side = Side {
        write: false,
        fields: true,
    };

    fn index(self) -> usize {
        usize::from(self.write) * 2 + usize::from(self.fields)
    }

    fn len(self, n: &Node) -> usize {
        if self.write {
            n.writes.len()
        } else {
            n.reads.len()
        }
    }

    /// The `i`th own entry of `n`, with its node if it is a write.
    fn entry(self, n: &Node, i: usize) -> (&Target, Option<NodeKey>) {
        if self.write {
            let (t, k) = &n.writes[i];
            (t, Some(*k))
        } else {
            (&n.reads[i], None)
        }
    }

    fn keeps(self, t: &Target) -> bool {
        !self.fields || is_field(t)
    }

    fn any(self, n: &Node) -> bool {
        match (self.write, self.fields) {
            (true, false) => n.any_write,
            (false, false) => n.any_read,
            (true, true) => n.any_field_write,
            (false, true) => n.any_field_read,
        }
    }

    /// The parts of `n` a read of this side enters.
    fn parts(self, n: &Node) -> impl Iterator<Item = &Part> {
        n.parts.iter().filter(move |p| self.any(&p.set.0))
    }

    /// Node `root`'s list as a caller reads it: its own entries but its
    /// `Param`s, then each part's list, each target once. Built bottom-up
    /// without recursion, each list once.
    fn list(self, root: &Node) -> &[Target] {
        let ix = self.index();
        let mut stack = vec![root];
        while let Some(&n) = stack.last() {
            if n.lists[ix].get().is_some() {
                stack.pop();
                continue;
            }
            let before = stack.len();
            stack.extend(
                self.parts(n)
                    .map(|p| &*p.set.0)
                    .filter(|c| c.lists[ix].get().is_none()),
            );
            if stack.len() > before {
                continue;
            }
            let mut seen = HashSet::new();
            let mut list = Vec::new();
            let own = (0..self.len(n)).map(|i| self.entry(n, i).0);
            let parts = self.parts(n).flat_map(|p| {
                p.set.0.lists[ix]
                    .get()
                    .expect("a part's list is built first")
                    .iter()
            });
            for t in own.chain(parts) {
                if self.keeps(t) && !matches!(t, Target::Param(_)) && seen.insert(t) {
                    list.push(t.clone());
                }
            }
            let _ = n.lists[ix].set(list);
            stack.pop();
        }
        root.lists[ix].get().expect("built above")
    }
}

/// A read of one side of a set (the module's rules): its own entries as
/// recorded, then each part's list, at the part's call node.
struct Read<'e> {
    side: Side,
    node: &'e Node,
    own: usize,
    part: usize,
    /// The current part's list and call node, and the next entry in it.
    inner: Option<(&'e [Target], NodeKey, usize)>,
    seen: HashSet<&'e Target>,
}

impl<'e> Read<'e> {
    fn new(node: &'e Node, side: Side) -> Self {
        Read {
            side,
            node,
            own: 0,
            part: 0,
            inner: None,
            seen: HashSet::new(),
        }
    }
}

impl<'e> Iterator for Read<'e> {
    type Item = (&'e Target, Option<NodeKey>);

    fn next(&mut self) -> Option<Self::Item> {
        let side = self.side;
        let node = self.node;
        while self.own < side.len(node) {
            let (t, k) = side.entry(node, self.own);
            self.own += 1;
            if side.keeps(t) {
                self.seen.insert(t);
                return Some((t, k));
            }
        }
        loop {
            if let Some((list, at, i)) = &mut self.inner {
                while let Some(t) = list.get(*i) {
                    *i += 1;
                    if self.seen.insert(t) {
                        return Some((t, side.write.then_some(*at)));
                    }
                }
                self.inner = None;
            }
            let p = node.parts.get(self.part)?;
            self.part += 1;
            if side.any(&p.set.0) {
                self.inner = Some((side.list(&p.set.0), p.at, 0));
            }
        }
    }
}
