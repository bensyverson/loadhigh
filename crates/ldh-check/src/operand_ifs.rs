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
use crate::mixed_types::{cast_text, side, to_fixed};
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
        let op_text = b.op_token().map_or("", |t| t.text(b.0.source)).to_owned();
        let place = format!("an operand of {op_text}");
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
                    Err(ArithError::Mixed { .. }) => {
                        self.arms_mixed(b, (&lv, &rv), (*xe, xt), (*ye, yt), &op_text);
                        return Some(Ty::Unknown);
                    }
                    Err(ArithError::LiteralRange { value, ty, left }) => {
                        let lit = if left { *xe } else { *ye };
                        if fresh(&mut reported, lit) {
                            self.literal_beside(lit, value, ty, &place);
                        }
                        refused = true;
                        continue;
                    }
                    Err(ArithError::FixedLiteralRange { ty, left, .. }) => {
                        let lit = if left { *xe } else { *ye };
                        if fresh(&mut reported, lit) {
                            self.literal_beside_fixed(lit, &ty, &place);
                        }
                        refused = true;
                        continue;
                    }
                    Err(e) => {
                        self.operands_refused(b, e);
                        return Some(Ty::Unknown);
                    }
                };
                refused |= self.pair_literal(op, (*xe, xt), (*ye, yt), &place, &mut reported);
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
        place: &str,
        reported: &mut Vec<usize>,
    ) -> bool {
        let lit = |t: &Ty| matches!(t.numeric(), Ty::IntLit(_) | Ty::FixedLit);
        let (le, lt, oe, ot) = if lit(xt) {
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
            self.compared_value(le, lt, oe, ot)
        } else {
            self.fixed_literal_operand(le, lt, ot, op, place)
        };
        if out {
            reported.push(start);
        }
        out
    }

    /// D-MIXED-TYPES at `b`, whose values `x` and `y` (of the operands'
    /// values `lv` and `rv`) do not meet. The remedy casts each operand
    /// with a value not of the one type holding every value, an `if` cast
    /// whole (03 ▸ Inference, Revision 93), so following it checks clean
    /// (review rv40 F4: it cast only to the first refused value's type).
    fn arms_mixed(
        &mut self,
        b: BinExpr<'a>,
        (lv, rv): (&Values<'a>, &Values<'a>),
        (xe, xt): (Expr<'a>, &Ty),
        (ye, yt): (Expr<'a>, &Ty),
        op_text: &str,
    ) {
        let (Some(lhs), Some(rhs)) = (b.lhs(), b.rhs()) else {
            return;
        };
        let all: Vec<&Ty> = lv.iter().chain(rv).map(|(_, t)| t).collect();
        let Some(one) = one_type(&all) else { return };
        let mut note = String::new();
        let mut cast = |e: Expr<'a>, values: &Values<'a>| {
            let (needs, lossy) = casts_to(values, &one);
            if !needs {
                return e.syntax().text().trim().to_owned();
            }
            let lossless = lossy.is_empty();
            if note.is_empty() {
                note = lossy;
            }
            if matches!(unparen(e), Expr::If(_)) {
                cast_text(Some(e), &one.to_string())
            } else {
                side(Some(e), &Some(one.to_string()), lossless)
            }
        };
        let (l, r) = (cast(lhs, lv), cast(rhs, rv));
        let fix = format!("{l} {op_text} {r}{note}");
        let text = |e: Expr<'a>| e.syntax().text().trim().to_owned();
        let d = self.mixed_diagnostic(b.0, (&text(xe), xt), (&text(ye), yt), &fix);
        crate::shadow::judge_site(&mut self.out.diags, d);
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

/// The one numeric type holding every type of `tys` (literals adapt), as
/// `min`, `max` and `clamp`'s remedy finds it; None where none is numeric.
pub(crate) fn one_type(tys: &[&Ty]) -> Option<Ty> {
    let counted = |t: &Ty| matches!(t.numeric(), Ty::Int(_) | Ty::Fx | Ty::Px | Ty::FixedLit);
    let mut one: Option<Ty> = None;
    for t in tys.iter().filter(|t| counted(t)) {
        one = Some(match one {
            None => t.numeric().clone(),
            Some(acc) => crate::one_type_args::joined(&acc, t.numeric()),
        });
    }
    one
}

/// Whether any of `values` needs a cast to meet `one`, and the remedy's
/// note for the first cast that may lose a value: an integer into one that
/// may not hold it, or into fixed point inexactly.
pub(crate) fn casts_to(values: &[(Expr<'_>, Ty)], one: &Ty) -> (bool, String) {
    let mut needs = false;
    let mut note = String::new();
    for (_, t) in values {
        let t = t.numeric();
        let counted = matches!(t, Ty::Int(_) | Ty::Fx | Ty::Px | Ty::FixedLit);
        if !counted || arith(Arith::Add, t, one).is_ok_and(|r| r == *one || !r.is_known()) {
            continue;
        }
        needs = true;
        let lossy = match (t, one) {
            (Ty::Int(f), Ty::Int(to)) if !f.fits_in(*to) => " (interpreter-checked)".to_owned(),
            (Ty::Int(f), to @ (Ty::Fx | Ty::Px)) => to_fixed(*f, to).1,
            _ => String::new(),
        };
        if note.is_empty() {
            note = lossy;
        }
    }
    (needs, note)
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
