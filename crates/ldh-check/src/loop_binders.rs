//! A `for` statement's binders: over an array, a ring, a pool or a
//! protocol, the element; over a range `a..b` or `a..=b`, the type its
//! bounds give; and a pair `for (i, x) in arr` over a top-level array of
//! records, its typed index `arr.Index` and its row (03 ▸ Arrays; rulings ▸
//! Forty-third round 4).
//!
//! A range's binder takes the bounds' common type by 04 §6's rows, as
//! `rand(0, len)` does, a typed index counting as the integer it is; two
//! integer literal bounds give the literal default, `u8`, where every value
//! of the range fits it (03 ▸ Inference). Anything else is untyped: a
//! negative or wider literal range, a fixed-point bound, and a pair's index
//! over anything but an array of records (question 203).

use ldh_syntax::ast::{BinExpr, BinOp, Expr, ForStmt, PatternShape};

use crate::check::{Checker, LocalKind};
use crate::implicit::single_binder;
use crate::patterns::PatternAt;
use crate::ty::{Arith, IntTy, Ty, arith};

impl<'a> Checker<'a, '_> {
    /// Checks `for p in e { … }`, binding `p` in the body's scope. Out of
    /// line, so the statement walk's frame stays small (tests/depth.rs).
    #[inline(never)]
    pub(crate) fn for_stmt(&mut self, f: ForStmt<'a>) {
        let it = f.iterable().map_or(Ty::Unknown, |e| self.expr(e));
        let elem = match &it {
            Ty::Array(t, _) | Ty::Ring(t, _) => (**t).clone(),
            _ => Ty::Unknown,
        };
        self.push();
        if let Some(p) = f.pattern() {
            match p.shape() {
                PatternShape::Tuple(subs) => {
                    let index = f
                        .iterable()
                        .and_then(|e| self.pair_index(e))
                        .unwrap_or(Ty::Unknown);
                    let two = subs.len() == 2;
                    for (k, sub) in subs.into_iter().enumerate() {
                        let ty = match (two, k) {
                            (true, 0) => index.clone(),
                            (true, _) => elem.clone(),
                            _ => Ty::Unknown,
                        };
                        self.bind_pattern(sub, &ty, PatternAt::Binding, LocalKind::Let, "for");
                    }
                }
                _ => {
                    let (ty, literal) = match f.iterable() {
                        Some(Expr::Binary(b)) if is_range(b) => self.range_binder(b),
                        _ => (elem, None),
                    };
                    self.bind_pattern(p, &ty, PatternAt::Binding, LocalKind::Let, "for");
                    if let (Some(t), Some(name)) = (literal, single_binder(p)) {
                        self.set_literal(name.text, t);
                    }
                }
            }
        }
        if let Some(b) = f.body() {
            self.block(b);
        }
        self.pop();
    }

    /// The typed index of the array `e` names, when it is a top-level array
    /// of records (typed_index.rs ▸ index_len) not hidden by a local or a
    /// field.
    fn pair_index(&self, e: Expr<'a>) -> Option<Ty> {
        let Expr::Name(n) = e else { return None };
        let name = n.name()?.text;
        if self.local(name).is_some() || self.owner_field(name).is_some() {
            return None;
        }
        let len = self.syms.index_len(name)?;
        Some(Ty::Index(
            name.to_owned(),
            crate::array_types::index_int(len),
        ))
    }

    /// The type of a range's binder, from its bounds' recorded types, and
    /// its literal type when both bounds are integer literals: the binder
    /// is then typed as a literal-only local is (literal_locals.rs).
    fn range_binder(&self, b: BinExpr<'a>) -> (Ty, Option<Ty>) {
        let bound = |e: Option<Expr<'a>>| {
            e.and_then(|e| self.out.expr_types.get(&self.key(e.syntax())))
                .map_or(Ty::Unknown, |t| t.numeric().clone())
        };
        let (lo, hi) = (bound(b.lhs()), bound(b.rhs()));
        match (&lo, &hi) {
            (Ty::IntLit(a), Ty::IntLit(z)) => {
                let last = if b.op() == Some(BinOp::RangeIncl) {
                    *z
                } else {
                    z.saturating_sub(1)
                };
                let fits = *a >= 0 && IntTy::U8.holds(last.max(*a));
                (Ty::Unknown, fits.then_some(Ty::Int(IntTy::U8)))
            }
            (Ty::Int(_) | Ty::IntLit(_), Ty::Int(_) | Ty::IntLit(_)) => {
                match arith(Arith::Add, &lo, &hi) {
                    Ok(t @ Ty::Int(_)) => (t, None),
                    _ => (Ty::Unknown, None),
                }
            }
            _ => (Ty::Unknown, None),
        }
    }
}

fn is_range(b: BinExpr<'_>) -> bool {
    matches!(b.op(), Some(BinOp::Range | BinOp::RangeIncl))
}
