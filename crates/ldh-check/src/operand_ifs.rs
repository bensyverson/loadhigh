//! An `if` standing as an operand, judged value by value (review rv36 F9;
//! 03 ▸ Inference, Revision 93): one whose values have no one type was
//! Unknown, so it met any operand unchecked, and one whose values are all
//! literals was typed as one literal, so a literal among them the partner
//! does not hold went unjudged or was reported at the whole `if` (review
//! rv40 F2, P1). Each value is judged as the operand would be, against
//! each value of the other operand (itself an `if` or not; review rv40
//! F5), so `n + (if c { w } else { m })` is D-MIXED-TYPES as `n + w` is,
//! and `n + (if c { 1 } else { 300 })` is D-LITERAL-RANGE at `300`; where
//! every pair meets in one type, that is the result's.

use ldh_syntax::ast::{BinExpr, Expr};

use crate::check::Checker;
use crate::ty::{Arith, ArithError, Ty, arith};

/// How many values of one `if` (through `else if`) are judged; past it the
/// rest stay unchecked, so a long chain costs a bounded walk.
const MAX_ARMS: usize = 64;

/// An operand's values with their types: an `if`'s, or the operand alone.
type Values<'a> = Vec<(Expr<'a>, Ty)>;

/// Whether an `if` operand typed `t` is judged value by value: one with no
/// one type, or one typed as a literal, whose values may be literals of
/// which one is out of range.
pub(crate) fn judged_by_value(t: &Ty) -> bool {
    matches!(t, Ty::Unknown | Ty::IntLit(_) | Ty::FixedLit)
}

/// Whether `t` is a type beyond a literal's, which a literal takes.
fn typed(t: &Ty) -> bool {
    t.is_known() && !matches!(t.numeric(), Ty::IntLit(_) | Ty::FixedLit)
}

impl<'a> Checker<'a, '_> {
    /// The values of `e` where it is an `if` (in parentheses or not; an
    /// `else if`'s values counted as its own), each with the type the walk
    /// recorded for it; empty for any other `e`.
    pub(crate) fn if_arms(&self, e: Expr<'a>) -> Values<'a> {
        let mut out = Vec::new();
        if !matches!(unparen(e), Expr::If(_)) {
            return out;
        }
        let mut todo = vec![e];
        while let Some(e) = todo.pop() {
            match unparen(e) {
                Expr::If(i) => {
                    if out.len() + todo.len() >= MAX_ARMS {
                        continue;
                    }
                    todo.extend(i.else_value());
                    todo.extend(i.then_value());
                }
                _ => {
                    let key = self.key(e.syntax());
                    let t = self.out.expr_types.get(&key).cloned();
                    out.push((e, t.unwrap_or(Ty::Unknown)));
                }
            }
        }
        out
    }

    /// The values of operand `e`, typed `t`, where it is an `if` judged by
    /// value ([`judged_by_value`]); None for any other operand.
    fn operand_values(&self, e: Expr<'a>, t: &Ty) -> Option<Values<'a>> {
        if !judged_by_value(t) {
            return None;
        }
        let arms = self.if_arms(e);
        (!arms.is_empty()).then_some(arms)
    }

    /// Where an operand of `b` (typed `l` and `r`) is an `if` judged by
    /// value and the other is known (or such an `if` too): judges each
    /// value of one against each of the other under `op`, reporting as `b`
    /// would with those values in the operands' places (a literal at the
    /// literal itself, once). The result: the one type every pair meets in,
    /// else Unknown; None where no operand is such an `if`, or where no
    /// value is of a type beyond a literal's (literals alone fold).
    #[inline(never)]
    pub(crate) fn operand_arms(&mut self, b: BinExpr<'a>, l: &Ty, r: &Ty, op: Arith) -> Option<Ty> {
        let (lhs, rhs) = (b.lhs()?, b.rhs()?);
        let (left, right) = (self.operand_values(lhs, l), self.operand_values(rhs, r));
        if left.is_none() && right.is_none() {
            return None;
        }
        if (left.is_none() && !l.is_known()) || (right.is_none() && !r.is_known()) {
            return None;
        }
        let lv = left.unwrap_or_else(|| vec![(lhs, l.clone())]);
        let rv = right.unwrap_or_else(|| vec![(rhs, r.clone())]);
        if !lv.iter().chain(&rv).any(|(_, t)| typed(t)) {
            return None;
        }
        let mut one: Option<Ty> = None;
        let mut refused = false;
        // The literals reported, by offset, so one beside several values
        // is reported once.
        let mut reported: Vec<usize> = Vec::new();
        for (xe, xt) in &lv {
            for (ye, yt) in &rv {
                if !xt.is_known() || !yt.is_known() {
                    one = Some(Ty::Unknown);
                    continue;
                }
                let res = match arith(op, xt, yt) {
                    Ok(res) => res,
                    Err(
                        ArithError::LiteralRange { left, .. }
                        | ArithError::FixedLiteralRange { left, .. },
                    ) => {
                        fresh(&mut reported, if left { *xe } else { *ye });
                        refused = true;
                        continue;
                    }
                    Err(_) => return Some(Ty::Unknown),
                };
                refused |= self.pair_literal(op, (*xe, xt), (*ye, yt), &mut reported);
                one = match one {
                    None => Some(res),
                    Some(o) if o == res => Some(o),
                    Some(_) => Some(Ty::Unknown),
                };
            }
        }
        Some(if refused {
            Ty::Unknown
        } else {
            one.unwrap_or(Ty::Unknown)
        })
    }

    /// D-LITERAL-RANGE at a fixed-point literal of the pair `x`, `y` that
    /// the other's type does not hold, or under a comparison at a literal
    /// of either kind; not again at a literal in `reported`. Whether one
    /// is out of range.
    fn pair_literal(
        &mut self,
        op: Arith,
        (xe, xt): (Expr<'a>, &Ty),
        (ye, yt): (Expr<'a>, &Ty),
        reported: &mut Vec<usize>,
    ) -> bool {
        let lit = |t: &Ty| matches!(t.numeric(), Ty::IntLit(_) | Ty::FixedLit);
        let (le, lt, _, ot) = if lit(xt) {
            (xe, xt, ye, yt)
        } else if lit(yt) {
            (ye, yt, xe, xt)
        } else {
            return false;
        };
        let start = le.syntax().range().0;
        if reported.contains(&start) {
            return true;
        }
        let out = if op == Arith::Compare {
            self.compared_value(le, lt, ot)
        } else {
            self.fixed_literal_operand(le, lt, ot, op)
        };
        if out {
            reported.push(start);
        }
        out
    }
}

/// Whether `lit` is not yet in `reported`, adding it.
fn fresh(reported: &mut Vec<usize>, lit: Expr<'_>) -> bool {
    let start = lit.syntax().range().0;
    if reported.contains(&start) {
        return false;
    }
    reported.push(start);
    true
}

/// `e` with its parentheses taken off.
pub(crate) fn unparen(mut e: Expr<'_>) -> Expr<'_> {
    while let Expr::Paren(p) = e {
        match p.inner() {
            Some(i) => e = i,
            None => break,
        }
    }
    e
}
