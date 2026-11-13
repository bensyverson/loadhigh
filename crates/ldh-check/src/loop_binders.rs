//! A `for` statement's binders: over an array, a ring, a pool or a
//! protocol, the element; over a range `a..b` or `a..=b`, the type its
//! bounds give; and a pair `for (i, x) in arr` over a top-level array, its
//! typed index `arr.Index` and its element, over a table its row type
//! `t.Row` and its row (03 ▸ Arrays; rulings ▸ Forty-third round 4,
//! Forty-eighth round 20, 21 and 25).
//!
//! A range's binder takes the bounds' common type by 04 §6's rows, as
//! `rand(0, len)` does, a typed index counting as the integer it is; two
//! integer literal bounds give the smallest type holding every value of the
//! range, as a literal-only local's literals do (03 ▸ Inference; rulings ▸
//! Forty-sixth round 5 and 8). A pair's index over an array that is a field
//! or a local is a plain `u8` up to 256 elements and a `u16` past that,
//! whatever the element (question 212). Anything else is untyped: a
//! fixed-point bound, and a pair's index over a pool, which has none.

use ldh_diag::Code;
use ldh_syntax::ast::{BinExpr, BinOp, Expr, ForStmt, PatternShape};

use crate::check::{Checker, LocalKind};
use crate::implicit::single_binder;
use crate::literal_locals::int_holding;
use crate::patterns::PatternAt;
use crate::ty::{Arith, IntTy, Ty, arith};

impl<'a> Checker<'a, '_> {
    /// Checks `for p in e { … }`, binding `p` in the body's scope. Out of
    /// line, so the statement walk's frame stays small (tests/depth.rs).
    #[inline(never)]
    pub(crate) fn for_stmt(&mut self, f: ForStmt<'a>) {
        let it = f.iterable().map_or(Ty::Unknown, |e| self.expr(e));
        if let Some(e) = f.iterable() {
            self.optional_result(&it, e, crate::chain_misuse::Misuse::Iterated);
        }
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
                        .or_else(|| plain_index(&it))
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
        self.pool_binder(f, &it);
        if let Some(b) = f.body() {
            self.block(b);
        }
        self.pop();
    }

    /// D-POOL-TYPE-PLACE at `f`'s element binder (`x` of `for x in …` or
    /// `for (i, x) in …`) where the element of `it`, the iterable's type,
    /// or of a list literal the checker left untyped, read by its elements
    /// (`for x in [into, rocks]`), is or holds a pool: the binder is a
    /// local that keeps it (review rv63 F8). A pool's own members (`for b
    /// in into`) are actors, and a discarded element (`_`) keeps nothing.
    /// Out of line, so `for_stmt`'s frame stays as it was (tests/depth.rs).
    #[inline(never)]
    fn pool_binder(&mut self, f: ForStmt<'a>, it: &Ty) {
        let elem = match it {
            Ty::Array(t, _) | Ty::Ring(t, _) => Some((**t).clone()),
            Ty::Unknown => match f.iterable().and_then(|e| self.list_by_elements(e)) {
                Some(Ty::Array(t, _)) => Some(*t),
                _ => None,
            },
            _ => None,
        };
        let (Some(elem), Some(p)) = (elem, f.pattern()) else {
            return;
        };
        let binder = match p.shape() {
            PatternShape::Tuple(subs) if subs.len() == 2 => single_binder(subs[1]),
            PatternShape::Tuple(_) => None,
            _ => single_binder(p),
        };
        self.pool_local("for", binder, &elem);
    }

    /// The typed index of the array `e` names, when it is a top-level
    /// array (typed_index.rs ▸ index_of), or the row type of the table it
    /// names, not hidden by a local or a field.
    fn pair_index(&self, e: Expr<'a>) -> Option<Ty> {
        let Expr::Name(n) = e else { return None };
        let name = n.name()?.text;
        if self.local(name).is_some() || self.owner_field(name).is_some() {
            return None;
        }
        self.syms.index_of(name).or_else(|| self.syms.row_of(name))
    }

    /// The type of a range's binder, from its bounds' recorded types, and
    /// its literal type when both bounds are integer literals: the binder
    /// is then typed as a literal-only local is (literal_locals.rs).
    fn range_binder(&self, b: BinExpr<'a>) -> (Ty, Option<crate::literal_locals::Promotable>) {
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
                let t = int_holding((*a).min(last), (*a).max(last)).unwrap_or(Ty::Unknown);
                (t, None)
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

impl<'a> Checker<'a, '_> {
    /// D-TYPE-MISMATCH at each bound of range `b` that is a known type but
    /// no integer (review rv37 F5: `0..f`, `0..2.5` and `0..b` checked
    /// clean); a fixed-point bound's remedy rounds, to the other bound's
    /// integer type or a `u8` (question 213).
    #[inline(never)]
    pub(crate) fn range_bounds_not_integers(&mut self, b: BinExpr<'a>, lo: &Ty, hi: &Ty) {
        let (lo, hi) = (lo.numeric().clone(), hi.numeric().clone());
        for (e, t, other) in [(b.lhs(), &lo, &hi), (b.rhs(), &hi, &lo)] {
            let Some(e) = e else { continue };
            if matches!(t, Ty::Unknown | Ty::Int(_) | Ty::IntLit(_)) {
                continue;
            }
            let got = t.clone().defaulted().to_string();
            let (start, end) = e.syntax().range();
            let d = self.diagnostic(
                Code::TypeMismatch,
                start,
                end,
                &[
                    ("want", "an integer"),
                    ("place", "bound of a range"),
                    ("got", &got),
                    ("expr", e.syntax().text()),
                ],
            );
            let d = match (t, other) {
                (Ty::Fx | Ty::Px | Ty::FixedLit, Ty::Int(to)) => self.rounded(d, *to, t, e),
                (Ty::Fx | Ty::Px | Ty::FixedLit, _) => self.rounded(d, IntTy::U8, t, e),
                _ => d.with_remedy("write an integer bound"),
            };
            crate::shadow::judge_site(&mut self.out.diags, d);
        }
    }
}

/// A pair binder's index over an array with no typed index (a field's or a
/// local's): a `u8` up to 256 elements and a `u16` past that, whatever the
/// element (rulings ▸ Forty-eighth round 20, question 212).
fn plain_index(it: &Ty) -> Option<Ty> {
    match it {
        Ty::Array(_, Some(n)) => Some(Ty::Int(crate::array_types::index_int(*n))),
        _ => None,
    }
}

fn is_range(b: BinExpr<'_>) -> bool {
    matches!(b.op(), Some(BinOp::Range | BinOp::RangeIncl))
}
