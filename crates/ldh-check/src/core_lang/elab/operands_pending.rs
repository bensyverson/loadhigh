//! An `if` whose values are all literals is a literal (rulings ▸
//! Fifty-ninth round 4; 04 Revision 102), so beside another literal it
//! folds as two literals do and under unary minus it is negated, value by
//! value: `1 + (if c { 1 } else { 300 })` is the waiting
//! `if c { 2 } else { 301 }`, which its place or partner then types. A
//! literal shifted by a constant count is folded the same way.
//!
//! Each value is folded in a copy of the `if`'s shape, so the result keeps
//! the source's conditions and their order. Two such `if`s side by side
//! give one value per pair of values; past [`MAX_PAIRS`], or beside a value
//! set, integers fold into a value set instead (operands_set.rs), the same
//! values without the tree. No limit changes what an expression means
//! (review rv46 M8).

use ldh_ir::ast::Origin;
use ldh_syntax::ast::BinOp as SOp;

use super::operands::At;
use super::work::PendingIf;
use super::{Elab, Lit, Val};

/// The most values two `if`s of literals side by side fold into as a tree.
const MAX_PAIRS: usize = 256;

/// How one literal value of an `if` of literals is folded.
pub(super) type Leaf<'f, 'a, 's> = dyn FnMut(&mut Elab<'a, 's>, Lit, Origin) -> Val + 'f;

impl<'a, 's> Elab<'a, 's> {
    /// `l op r` under `at`, both waiting and at least one an `if` of
    /// literals: each value folded with the other side.
    #[inline(never)]
    pub(super) fn fold_pending(&mut self, at: &At, l: Val, r: Val) -> Val {
        // `none` has no default to fold with: it is refused once, as alone.
        if holds_none(&l) || holds_none(&r) {
            let (l, r) = (self.settle(l), self.settle(r));
            return self.arith(at, l, r);
        }
        // Past the limit, integers fold into a value set, value by value
        // still (operands_set.rs); a fixed-point or saturating fold keeps
        // the tree, which a value set cannot join.
        let sets = l.holds_set() || r.holds_set();
        let ints = super::operands::literals(&l)
            .iter()
            .chain(&super::operands::literals(&r))
            .all(|v| v.int().is_some());
        let saturating = matches!(at.op, SOp::SatAdd | SOp::SatSub);
        let over = values(&l).saturating_mul(values(&r)) > MAX_PAIRS;
        if (over || sets) && ints && !saturating {
            return self.fold_set(at, l, r);
        }
        if sets {
            let why = self.defect(
                at.whole,
                "a fixed-point or saturating fold of a value set (operands_set.rs)".to_owned(),
            );
            return Val::unknown(at.whole, why);
        }
        match (l, r) {
            (Val::Pending(p), r) => {
                let mut leaf = |s: &mut Self, a: Lit, ao: Origin| {
                    let lv = Val::Lit { lit: a, origin: ao };
                    s.fold_beside(at, lv, r.clone())
                };
                self.map_pending(*p, at.whole, &mut leaf)
            }
            (Val::Lit { lit: a, origin: ao }, Val::Pending(p)) => {
                let mut leaf = |s: &mut Self, b: Lit, bo: Origin| s.fold(at, (a, ao), (b, bo));
                self.map_pending(*p, at.whole, &mut leaf)
            }
            (l, r) => self.arith(at, l, r),
        }
    }

    /// Literal `l` beside waiting `r`: two literals fold, else `r` is an
    /// `if` of literals.
    fn fold_beside(&mut self, at: &At, l: Val, r: Val) -> Val {
        match (l, r) {
            (Val::Lit { lit: a, origin: ao }, Val::Lit { lit: b, origin: bo }) => {
                self.fold(at, (a, ao), (b, bo))
            }
            (l, r) => self.fold_pending(at, l, r),
        }
    }

    /// `p` with each literal value replaced by `leaf`'s, at `origin`: still
    /// waiting where every value is, else typed as an `if`'s values meet.
    /// After the first value `leaf` refuses, the rest are not folded: a
    /// fault beside an `if` of literals (`(if c { 1 } else { 2 }) / 0`) is
    /// one fault, reported once (part 12 ▸ Unknown is poison; review rv46
    /// M9).
    #[inline(never)]
    pub(super) fn map_pending(
        &mut self,
        p: PendingIf,
        origin: Origin,
        leaf: &mut Leaf<'_, 'a, 's>,
    ) -> Val {
        let mut failed = None;
        self.map_pending_in(p, origin, &mut |s: &mut Self, lit: Lit, at: Origin| {
            if let Some(why) = failed {
                return Val::unknown(at, why);
            }
            let v = leaf(s, lit, at);
            if let Val::Unknown { why, .. } = v {
                failed = Some(why);
            }
            v
        })
    }

    /// As [`Self::map_pending`], every value folded: each value of a cast
    /// is its own literal, refused on its own (`(if c { 300 } else { 400 })
    /// as u8` is two errors, as two literal casts are).
    #[inline(never)]
    pub(super) fn map_pending_each(
        &mut self,
        p: PendingIf,
        origin: Origin,
        leaf: &mut Leaf<'_, 'a, 's>,
    ) -> Val {
        self.map_pending_in(p, origin, leaf)
    }

    fn map_pending_in(&mut self, p: PendingIf, origin: Origin, leaf: &mut Leaf<'_, 'a, 's>) -> Val {
        let PendingIf {
            cond,
            then,
            otherwise,
            ..
        } = p;
        let then = self.map_value(then, leaf);
        let otherwise = self.map_value(otherwise, leaf);
        if then.waiting() && otherwise.waiting() {
            return Val::Pending(Box::new(PendingIf {
                cond,
                then,
                otherwise,
                origin,
            }));
        }
        let (then, otherwise) = self.meet_arms(origin, then, otherwise);
        self.built(origin, None, Val::Typed(cond), (then, otherwise))
    }

    fn map_value(&mut self, v: Val, leaf: &mut Leaf<'_, 'a, 's>) -> Val {
        match v {
            Val::Lit { lit, origin } => leaf(self, lit, origin),
            Val::Pending(p) => {
                let origin = p.origin;
                self.map_pending_in(*p, origin, leaf)
            }
            // Every caller takes a value set apart first (operands_set.rs).
            Val::Set(s) => {
                let why = self.defect(s.origin, "a value set mapped as an if's value".to_owned());
                Val::unknown(s.origin, why)
            }
            v => v,
        }
    }
}

/// How many literal values `v` stands for.
fn values(v: &Val) -> usize {
    match v {
        Val::Pending(p) => PendingIf::literals_of(&p.then, &p.otherwise).len(),
        _ => 1,
    }
}

fn holds_none(v: &Val) -> bool {
    match v {
        Val::Lit { lit, .. } => *lit == Lit::None,
        Val::Pending(p) => PendingIf::literals_of(&p.then, &p.otherwise).contains(&Lit::None),
        _ => false,
    }
}
