//! What each value in a handler reads of the handler's binders, followed
//! through the body (design part 12 ▸ Inference that stays, Event payloads;
//! review rv51 F1 to F3): infer_event_relays.rs asks it of each `emit`'s
//! values. Reading only an `emit`'s own expression missed a relay written
//! through a local (`let t = a; emit B(t)`) or an `if` (`if ok { a } else
//! { a }`), which then typed its event as an outside `emit` would and
//! rotated a cycle of them to the cap; three reviews found the next
//! spelling of it.
//!
//! So a value's reading is computed through what it passes on: a local
//! reads what every write to it reads, joined (a `let`'s value, each later
//! assignment of a `var`, flow-insensitively, so a loop's later write
//! reaches an earlier read), an `if`'s arms join, and an operation with
//! literals that keeps its operand's type passes its operand's reading on.
//! The join is conservative: a binder passed through on every path is a
//! plain relay; a local written twice with different readings, an arm
//! that is not the same binder, and a binder read inside any other form (a
//! call, a field, an array, a cast, a narrowing `if let`) is a non-plain
//! read of the binders it touches, never Free. A local bound by a form the
//! scan does not know reads every binder. The fixed point is found by a
//! worklist over the writes: a reading only rises (unknown, then Free or
//! one binder, then the binders touched), so each write is evaluated again
//! only when a local it reads rises.

use std::collections::{HashMap, HashSet};

use super::super::resolve::{Res, Slot};
use super::super::stmt::Block;
use super::super::tree::{Expr, ExprKind, Place, PlaceBase};
use super::Names;
use super::infer_event_writes::{How, Write, writes};
use super::walk::{Part, parts, place_indices};

/// What a value reads of the handler's binders.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(super) enum Flow {
    /// None of them.
    Free,
    /// The binder at this position, passed through: a plain relay.
    Bare(usize),
    /// These binder positions (sorted), not as one passed through.
    Binder(Vec<usize>),
}

impl Flow {
    /// The binder positions the value reads.
    pub(super) fn touched(&self) -> Vec<usize> {
        match self {
            Flow::Free => Vec::new(),
            Flow::Bare(i) => vec![*i],
            Flow::Binder(s) => s.clone(),
        }
    }
}

/// `a` joined with `b`, `a` None while nothing has reached it.
fn join(a: Option<&Flow>, b: &Flow) -> Flow {
    match (a, b) {
        (None, b) => b.clone(),
        (Some(Flow::Free), Flow::Free) => Flow::Free,
        (Some(Flow::Bare(i)), Flow::Bare(j)) if i == j => Flow::Bare(*i),
        (Some(a), b) => {
            let mut s = a.touched();
            union(&mut s, &b.touched());
            Flow::Binder(s)
        }
    }
}

fn union(into: &mut Vec<usize>, more: &[usize]) {
    into.extend_from_slice(more);
    into.sort_unstable();
    into.dedup();
}

/// One expression node's reading while it is folded: what it reads (None
/// while a local it passes on has none yet), the binders anywhere in it,
/// and whether it is made of literals alone.
#[derive(Clone)]
struct Sum {
    val: Option<Flow>,
    touch: Vec<usize>,
    lit: bool,
}

/// The readings of one handler's locals.
pub(super) struct Flows<'n> {
    names: &'n Names,
    /// The handler's binders' slots, by position.
    binders: Vec<Option<Slot>>,
    env: HashMap<Slot, Flow>,
    /// The locals some write reaches.
    known: HashSet<Slot>,
    /// The slots an `if let NAME` or `guard let NAME` narrows: a read of
    /// one has another type than the slot's.
    narrowed: HashSet<Slot>,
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
            narrowed: HashSet::new(),
        };
        let (writes, narrowed) = writes(b, names, (file, item_start));
        f.narrowed.extend(narrowed);
        f.known = writes.iter().map(|w| w.slot).collect();
        f.settle(&writes);
        f
    }

    /// What value `e` reads of the binders.
    pub(super) fn value(&self, e: &Expr<'_>) -> Flow {
        self.sum(e).val.unwrap_or(Flow::Free)
    }

    /// Joins every write into its local until nothing rises.
    fn settle(&mut self, writes: &[Write<'_, '_>]) {
        let mut readers: HashMap<Slot, Vec<usize>> = HashMap::new();
        for (w, write) in writes.iter().enumerate() {
            let mut read = Vec::new();
            self.locals_read(write.value, &mut read);
            read.sort_by_key(|s| s.0);
            read.dedup();
            for s in read {
                readers.entry(s).or_default().push(w);
            }
        }
        let mut queued = vec![true; writes.len()];
        let mut queue: Vec<usize> = (0..writes.len()).rev().collect();
        while let Some(w) = queue.pop() {
            queued[w] = false;
            let write = &writes[w];
            let sum = self.sum(write.value);
            let given = match (write.how, sum.val) {
                (How::Value, Some(v)) => v,
                (How::Value, None) => continue,
                (How::Bind, _) if sum.touch.is_empty() => Flow::Free,
                (How::Update, _) if sum.touch.is_empty() => continue,
                (_, _) => Flow::Binder(sum.touch),
            };
            let old = self.env.get(&write.slot);
            let new = join(old, &given);
            if old == Some(&new) {
                continue;
            }
            self.env.insert(write.slot, new);
            for &r in readers.get(&write.slot).into_iter().flatten() {
                if !queued[r] {
                    queued[r] = true;
                    queue.push(r);
                }
            }
        }
    }

    /// The local slots expression `e` reads, places' bases included.
    fn locals_read(&self, e: &Expr<'_>, out: &mut Vec<Slot>) {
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
            if let Some(Res::Local(s) | Res::Temp(s)) = res {
                out.push(*s);
            }
        }
    }

    /// What the local or binder at `res` reads; None while nothing has
    /// reached a local.
    fn leaf(&self, res: Option<&Res>) -> Option<Flow> {
        let Some(Res::Local(s) | Res::Temp(s)) = res else {
            return Some(Flow::Free);
        };
        let narrowed = self.narrowed.contains(s);
        if let Some(i) = self.binders.iter().position(|b| *b == Some(*s)) {
            return Some(if narrowed {
                Flow::Binder(vec![i])
            } else {
                Flow::Bare(i)
            });
        }
        if !self.known.contains(s) {
            // Bound by a form this scan does not know: it may hold any
            // binder, and never passes one through.
            let all: Vec<usize> = (0..self.binders.len()).collect();
            return Some(if all.is_empty() {
                Flow::Free
            } else {
                Flow::Binder(all)
            });
        }
        match self.env.get(s)? {
            Flow::Bare(i) if narrowed => Some(Flow::Binder(vec![*i])),
            f => Some(f.clone()),
        }
    }

    /// `e`'s reading, folded from its parts by a loop (values nest as deep
    /// as the source).
    fn sum(&self, e: &Expr<'_>) -> Sum {
        enum Node<'x, 'a> {
            Expr(&'x Expr<'a>),
            Place(&'x Place<'a>),
        }
        let mut todo: Vec<(Node, Option<usize>)> = vec![(Node::Expr(e), None)];
        let mut done: Vec<Sum> = Vec::new();
        let mut kids = Vec::new();
        while let Some((n, expanded)) = todo.pop() {
            match (n, expanded) {
                (Node::Expr(x), None) => {
                    parts(x, &mut kids);
                    todo.push((Node::Expr(x), Some(kids.len())));
                    for k in kids.drain(..).rev() {
                        todo.push((
                            match k {
                                Part::Expr(y) => Node::Expr(y),
                                Part::Place(p) => Node::Place(p),
                            },
                            None,
                        ));
                    }
                }
                (Node::Place(p), None) => {
                    let ixs: Vec<&Expr<'_>> = place_indices(p).collect();
                    todo.push((Node::Place(p), Some(ixs.len())));
                    todo.extend(ixs.into_iter().rev().map(|i| (Node::Expr(i), None)));
                }
                (Node::Expr(x), Some(k)) => {
                    let sums = done.split_off(done.len() - k);
                    done.push(self.combine(x, sums));
                }
                (Node::Place(p), Some(k)) => {
                    let sums = done.split_off(done.len() - k);
                    let base = match p.base {
                        PlaceBase::Name(_) | PlaceBase::Temp(_) => {
                            self.leaf(self.names.by_origin.get(&p.origin))
                        }
                        PlaceBase::Missing => None,
                    };
                    let mut touch = base.map(|b| b.touched()).unwrap_or_default();
                    for s in &sums {
                        union(&mut touch, &s.touch);
                    }
                    done.push(Sum {
                        val: None,
                        touch,
                        lit: false,
                    });
                }
            }
        }
        done.pop().unwrap_or(Sum {
            val: Some(Flow::Free),
            touch: Vec::new(),
            lit: false,
        })
    }

    /// Node `x`'s reading from its parts' `sums`, in source order.
    fn combine(&self, x: &Expr<'_>, sums: Vec<Sum>) -> Sum {
        use ldh_syntax::ast::{BinOp, UnOp};
        let mut touch = Vec::new();
        for s in &sums {
            union(&mut touch, &s.touch);
        }
        match &x.kind {
            ExprKind::Name(_) | ExprKind::Temp(_) => {
                let val = self.leaf(self.names.by_origin.get(&x.origin));
                let touch = val.as_ref().map(Flow::touched).unwrap_or_default();
                Sum {
                    val,
                    touch,
                    lit: false,
                }
            }
            ExprKind::Lit(..) | ExprKind::Folded(_) => Sum {
                val: Some(Flow::Free),
                touch,
                lit: true,
            },
            // Operations with literals that keep their operand's type pass
            // its reading on (review rv50's follow-up; rv51 checked each).
            ExprKind::Unary(UnOp::Neg | UnOp::Not | UnOp::BitNot, _) => {
                sums.into_iter().next().unwrap_or(Sum {
                    val: Some(Flow::Free),
                    touch: Vec::new(),
                    lit: true,
                })
            }
            ExprKind::Binary(op, _, b)
                if !op.is_comparison()
                    && !matches!(op, BinOp::Range | BinOp::RangeIncl)
                    && (!matches!(op, BinOp::Shl | BinOp::Shr)
                        || matches!(b.kind, ExprKind::Lit(..) | ExprKind::Folded(_))) =>
            {
                let lit = sums.iter().all(|s| s.lit);
                let mut val = lit.then_some(Flow::Free);
                for v in sums
                    .iter()
                    .filter(|s| !s.lit)
                    .filter_map(|s| s.val.as_ref())
                {
                    val = Some(join(val.as_ref(), v));
                }
                Sum { val, touch, lit }
            }
            ExprKind::If(..) if sums.len() == 3 => {
                let (c, a, b) = (&sums[0], &sums[1], &sums[2]);
                let arms = match (&a.val, &b.val) {
                    (None, None) => None,
                    (None, Some(v)) | (Some(v), None) => Some(v.clone()),
                    (Some(x), Some(y)) => Some(join(Some(x), y)),
                };
                let val = match arms {
                    Some(Flow::Free) if !c.touch.is_empty() => Some(Flow::Binder(c.touch.clone())),
                    Some(Flow::Binder(mut s)) => {
                        union(&mut s, &c.touch);
                        Some(Flow::Binder(s))
                    }
                    v => v,
                };
                Sum {
                    val,
                    touch,
                    lit: false,
                }
            }
            _ => {
                let val = if touch.is_empty() {
                    Flow::Free
                } else {
                    Flow::Binder(touch.clone())
                };
                Sum {
                    val: Some(val),
                    touch,
                    lit: false,
                }
            }
        }
    }
}
