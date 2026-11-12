//! An `if` whose values are all literals is a literal (rulings ▸
//! Fifty-ninth round 4; 04 Revision 102), so beside another literal it
//! folds as two literals do and under unary minus it is negated, value by
//! value: `1 + (if c { 1 } else { 300 })` is the waiting
//! `if c { 2 } else { 301 }`, which its place or partner then types. A
//! literal shifted by a constant count is folded the same way.
//!
//! Each value is folded in a copy of the `if`'s shape, so the result keeps
//! the source's conditions and their order. Two such `if`s side by side
//! give one value per pair of values; past [`MAX_PAIRS`] each takes its
//! own default instead, as two typed values meet.

use ldh_ir::ast::Origin;

use super::operands::At;
use super::work::PendingIf;
use super::{Elab, Lit, Val};

/// The most values two `if`s of literals side by side fold into.
const MAX_PAIRS: usize = 256;

/// How one literal value of an `if` of literals is folded.
pub(super) type Leaf<'f, 'a, 's> = dyn FnMut(&mut Elab<'a, 's>, Lit, Origin) -> Val + 'f;

impl<'a, 's> Elab<'a, 's> {
    /// `l op r` under `at`, both waiting and at least one an `if` of
    /// literals: each value folded with the other side.
    #[inline(never)]
    pub(super) fn fold_pending(&mut self, at: &At, l: Val, r: Val) -> Val {
        // `none` has no default to fold with: it is refused once, as alone.
        if values(&l).saturating_mul(values(&r)) > MAX_PAIRS || holds_none(&l) || holds_none(&r) {
            let (l, r) = (self.settle(l), self.settle(r));
            return self.arith(at, l, r);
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
    #[inline(never)]
    pub(super) fn map_pending(
        &mut self,
        p: PendingIf,
        origin: Origin,
        leaf: &mut Leaf<'_, 'a, 's>,
    ) -> Val {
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
                self.map_pending(*p, origin, leaf)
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
