//! Which of a handler's binders each value in its body reads, followed
//! through the body (design part 12 ▸ Inference that stays, Event payloads;
//! review rv51 F1 to F3): infer_event_relays.rs asks it of each `emit`'s
//! values. A value that reads a binder is a relay, typed once its binder is
//! and then checked (04:30, rulings ▸ Sixty-seventh round 1); one that
//! reads none types its event from the start. Reading only an `emit`'s own
//! expression missed a relay written through a local (`let t = a; emit
//! B(t)`), which then typed its event as an outside `emit` would.
//!
//! So a value reads every binder named anywhere in it (an `if`'s condition,
//! an index, a call's argument), and every binder any local it names
//! reads: a local reads what every write to it reads (a `let`'s value,
//! each assignment, a pattern's or a loop's value, flow-insensitively, so a
//! loop's later write reaches an earlier read). A local bound by a form the
//! scan does not know reads every binder. The join is a union, so the fixed
//! point is found by a worklist over the writes: a local's binders only
//! grow, and each write is evaluated again only when a local it reads
//! grows.

use std::collections::{HashMap, HashSet};

use super::super::resolve::{Res, Slot};
use super::super::stmt::Block;
use super::super::tree::{Expr, ExprKind};
use super::Names;
use super::infer_event_writes::{Write, writes};
use super::walk::{Part, parts, place_indices};

/// The binders the locals of one handler read.
pub(super) struct Flows<'n> {
    names: &'n Names,
    /// The handler's binders' slots, by position.
    binders: Vec<Option<Slot>>,
    /// Per local, the binder positions it reads (sorted).
    env: HashMap<Slot, Vec<usize>>,
    /// The locals some write reaches.
    known: HashSet<Slot>,
}

impl<'n> Flows<'n> {
    /// The readings of the locals of handler body `b`, of item `item_start`
    /// in file `file`, whose binders take `binders`.
    pub(super) fn of(
        b: &Block<'_>,
        binders: Vec<Option<Slot>>,
        (file, item_start): (u32, u32),
        names: &'n Names,
    ) -> Flows<'n> {
        let mut f = Flows {
            names,
            binders,
            env: HashMap::new(),
            known: HashSet::new(),
        };
        let writes = writes(b, names, (file, item_start));
        f.known = writes.iter().map(|w| w.slot).collect();
        f.settle(&writes);
        f
    }

    /// The binder positions value `e` reads (sorted; empty for none).
    pub(super) fn value(&self, e: &Expr<'_>) -> Vec<usize> {
        let mut read = Vec::new();
        self.reads(e, &mut read, &mut Vec::new());
        read.sort_unstable();
        read.dedup();
        read
    }

    /// Joins every write into its local until nothing grows.
    fn settle(&mut self, writes: &[Write<'_, '_>]) {
        let mut readers: HashMap<Slot, Vec<usize>> = HashMap::new();
        for (w, write) in writes.iter().enumerate() {
            let mut locals = Vec::new();
            self.reads(write.value, &mut Vec::new(), &mut locals);
            locals.sort_by_key(|s| s.0);
            locals.dedup();
            for s in locals {
                readers.entry(s).or_default().push(w);
            }
        }
        let mut queued = vec![true; writes.len()];
        let mut queue: Vec<usize> = (0..writes.len()).rev().collect();
        while let Some(w) = queue.pop() {
            queued[w] = false;
            let write = &writes[w];
            let mut given = Vec::new();
            self.reads(write.value, &mut given, &mut Vec::new());
            let old = self.env.entry(write.slot).or_default();
            let before = old.len();
            old.extend(given);
            old.sort_unstable();
            old.dedup();
            if old.len() == before {
                continue;
            }
            for &r in readers.get(&write.slot).into_iter().flatten() {
                if !queued[r] {
                    queued[r] = true;
                    queue.push(r);
                }
            }
        }
    }

    /// The binder positions expression `e` reads, into `binders`, and the
    /// local slots it names, places' bases included, into `locals`.
    fn reads(&self, e: &Expr<'_>, binders: &mut Vec<usize>, locals: &mut Vec<Slot>) {
        let mut stack = vec![Part::Expr(e)];
        let mut kids = Vec::new();
        while let Some(p) = stack.pop() {
            let res = match p {
                Part::Expr(x) => {
                    parts(x, &mut kids);
                    stack.append(&mut kids);
                    match x.kind {
                        ExprKind::Name(_) | ExprKind::Temp(_) => {
                            self.names.by_origin.get(&x.origin)
                        }
                        _ => None,
                    }
                }
                Part::Place(pl) => {
                    stack.extend(place_indices(pl).map(Part::Expr));
                    self.names.by_origin.get(&pl.origin)
                }
            };
            let Some(Res::Local(s) | Res::Temp(s)) = res else {
                continue;
            };
            locals.push(*s);
            if let Some(i) = self.binders.iter().position(|b| *b == Some(*s)) {
                binders.push(i);
            } else if !self.known.contains(s) {
                // Bound by a form this scan does not know: it may hold any
                // binder.
                binders.extend(0..self.binders.len());
            } else if let Some(read) = self.env.get(s) {
                binders.extend_from_slice(read);
            }
        }
    }
}
