//! A range's bounds (04 §6: they meet as the operands of `+` do, one
//! integer type), for the `for` statement that iterates it: two literals,
//! or `if`s of literals, in the smallest type holding every value.

use ldh_ir::ast::{Expr as Typed, ExprKind as TKind, Origin, Type};
use ldh_syntax::ast::BinOp as SOp;

use super::super::tree::Expr;
use super::operands::{At, Form, integer, literals, unknown};
use super::{Elab, Site, Val, Want};

impl<'a> Elab<'a, '_> {
    /// A range's bounds `lo..hi` (04 §6: they meet as the operands of `+`
    /// do, one integer type), for the `for` statement that iterates it
    /// (the statements leaf): both typed in that one type, or None after
    /// a reported refusal.
    pub fn range(
        &mut self,
        whole: Origin,
        op: SOp,
        lo: &Expr<'a>,
        hi: &Expr<'a>,
    ) -> Option<(ldh_ir::ast::Expr, ldh_ir::ast::Expr)> {
        if self.no_value_bound(lo, hi) {
            return None;
        }
        let at = At {
            whole,
            op,
            text: self.op_text(op, lo.origin, hi.origin),
            form: Form::Operator,
        };
        let (l, r) = (self.synth(lo), self.synth(hi));
        let (l, r) = self.bounds(&at, l, r);
        match (l, r) {
            (Val::Typed(l), Val::Typed(r)) if l.ty == r.ty => Some((l, r)),
            (Val::Typed(_), Val::Typed(_)) => {
                self.defect(whole, "a range whose bounds did not meet".to_owned());
                None
            }
            _ => None,
        }
    }

    /// The type of the binder of range `from..to` (`op`): the bounds' one
    /// type, but where both are integer literals, the smallest type holding
    /// every value the range gives (03 ▸ Arrays), so `0..256` is a `u8`
    /// though its bounds are `u16`s.
    pub fn range_binder_type(op: SOp, from: &Typed, to: &Typed) -> Type {
        let constant = |e: &Typed| match (&e.kind, &e.ty) {
            (TKind::Const(v), Type::Scalar(s)) if s.integer() => Some(v.raw()),
            _ => None,
        };
        if let (SOp::Range, Some(a), Some(b)) = (op, constant(from), constant(to))
            && b > a
            && let Some(s) =
                super::if_expr::ints_holding(&[super::Lit::Int(a), super::Lit::Int(b - 1)], false)
        {
            return Type::Scalar(s);
        }
        from.ty.clone()
    }

    /// A typed bound that is no integer, refused by the `Integer` want.
    fn integer_bound(&mut self, v: Val) -> Val {
        match &v {
            Val::Typed(e) if !integer(&e.ty) => self.fit(v, &Want::Integer(Site::bound())),
            _ => v,
        }
    }

    /// Each typed bound an integer (D-TYPE-MISMATCH, `bound of a range`),
    /// then the pair met as `+` meets it; two literals in the smallest type
    /// holding both.
    fn bounds(&mut self, at: &At, l: Val, r: Val) -> (Val, Val) {
        let l = self.integer_bound(l);
        let r = self.integer_bound(r);
        if let Some(why) = unknown(&l, &r) {
            return (Val::unknown(l.origin(), why), Val::unknown(r.origin(), why));
        }
        // Two literals, or `if`s of literals (rulings ▸ Fifty-ninth round
        // 4), in the smallest type holding every value; else each its
        // default.
        let (l, r) = if l.waiting() && r.waiting() {
            let mut lits = literals(&l);
            lits.extend(literals(&r));
            if let Some(s) = super::if_expr::ints_holding(&lits, false) {
                let want = Want::Exactly(Type::Scalar(s), Site::bound());
                return (self.fit(l, &want), self.fit(r, &want));
            }
            (self.settle(l), self.settle(r))
        } else {
            (l, r)
        };
        let (lo, hi) = (l.origin(), r.origin());
        match self.arith(at, l, r) {
            Val::Typed(e) => match e.kind {
                ldh_ir::ast::ExprKind::Binary { lhs, rhs, .. } => {
                    (Val::Typed(*lhs), Val::Typed(*rhs))
                }
                _ => {
                    let why = self.defect(at.whole, "a range's bounds folded".to_owned());
                    (Val::unknown(lo, why), Val::unknown(hi, why))
                }
            },
            Val::Unknown { why, .. } => (Val::unknown(lo, why), Val::unknown(hi, why)),
            v => {
                let v = self.settle(v);
                let why = match v {
                    Val::Unknown { why, .. } => why,
                    _ => self.defect(at.whole, "a range's bounds folded".to_owned()),
                };
                (Val::unknown(lo, why), Val::unknown(hi, why))
            }
        }
    }
}
