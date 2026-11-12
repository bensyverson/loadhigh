//! An `if` whose values have no one type, standing as an operand (review
//! rv36 F9; 03 ▸ Inference, Revision 93): it was Unknown, so it met any
//! operand unchecked. Each value is judged as the operand would be, so
//! `n + (if c { w } else { m })` is D-MIXED-TYPES as `n + w` is, and
//! `n + (if c { 1 } else { 300 })` is D-LITERAL-RANGE at `300`; where every
//! value meets the other operand in one type, that is the result's.

use ldh_syntax::ast::{BinExpr, Expr};

use crate::check::Checker;
use crate::ty::{Arith, ArithError, Ty, arith};

/// How many values of one `if` (through `else if`) are judged; past it the
/// rest stay unchecked, so a long chain costs a bounded walk.
const MAX_ARMS: usize = 64;

impl<'a> Checker<'a, '_> {
    /// The values of `e` where it is an `if` (in parentheses or not; an
    /// `else if`'s values counted as its own), each with the type the walk
    /// recorded for it; empty for any other `e`.
    pub(crate) fn if_arms(&self, e: Expr<'a>) -> Vec<(Expr<'a>, Ty)> {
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

    /// Where one operand of `b` (typed `l` and `r`) is an `if` with no one
    /// type and the other is typed: judges each value against the other
    /// operand under `op`, reporting as `b` would with that value in the
    /// `if`'s place (a literal at the value itself). The result: the one
    /// type every value meets the other operand in, else Unknown; None where
    /// neither operand is such an `if`.
    #[inline(never)]
    pub(crate) fn operand_arms(&mut self, b: BinExpr<'a>, l: &Ty, r: &Ty, op: Arith) -> Option<Ty> {
        let left = match (l, r) {
            (Ty::Unknown, r) if r.is_known() => true,
            (l, Ty::Unknown) if l.is_known() => false,
            _ => return None,
        };
        let (side, other_e, other) = if left {
            (b.lhs()?, b.rhs()?, r)
        } else {
            (b.rhs()?, b.lhs()?, l)
        };
        let arms = self.if_arms(side);
        if arms.is_empty() {
            return None;
        }
        let op_text = b.op_token().map_or("", |t| t.text(b.0.source)).to_owned();
        let place = format!("an operand of {op_text}");
        let mut one: Option<Ty> = None;
        let mut refused = false;
        for (arm, t) in arms {
            if !t.is_known() {
                one = Some(Ty::Unknown);
                continue;
            }
            let (x, y) = if left { (&t, other) } else { (other, &t) };
            match arith(op, x, y) {
                Ok(res) => {
                    let lit = if op == Arith::Compare {
                        self.compared_value(arm, &t, other_e, other)
                    } else {
                        self.fixed_literal_operand(arm, &t, other, op, &place)
                    };
                    refused |= lit;
                    one = match one {
                        None => Some(res),
                        Some(o) if o == res => Some(o),
                        Some(_) => Some(Ty::Unknown),
                    };
                }
                Err(ArithError::LiteralRange { value, ty, .. }) => {
                    self.literal_beside(arm, value, ty, &place);
                    refused = true;
                }
                Err(ArithError::FixedLiteralRange { ty, .. }) => {
                    self.literal_beside_fixed(arm, &ty, &place);
                    refused = true;
                }
                Err(e) => {
                    self.operands_refused(b, e);
                    return Some(Ty::Unknown);
                }
            }
        }
        Some(if refused {
            Ty::Unknown
        } else {
            one.unwrap_or(Ty::Unknown)
        })
    }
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
