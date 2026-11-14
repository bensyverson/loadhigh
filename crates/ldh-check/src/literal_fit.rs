//! An integer literal takes its context's type (04 §6), and two contexts
//! that did not check the value against it are checked here (review rv22,
//! leaf `1RMWGH`): a comparison's other side (03 ▸ Checking: the expected
//! type a comparison gives), so `w < 256` with a `u8` `w` is D-LITERAL-RANGE
//! rather than a test that is always true, and a checked cast, so
//! `(0 - 1) as u8` is D-LITERAL-RANGE rather than a check that always
//! fires; `as!` takes the low bits and is not checked.

use ldh_syntax::ast::{CastExpr, Expr};

use crate::check::Checker;
use crate::ty::{Arith, Ty};
use crate::write::holds_int;

/// The type of an `if` expression whose values, typed `a` and `b` against
/// the integer place type `want`, are integer literals or of that type:
/// `want` where it holds each literal, else a literal it does not hold, so
/// the place reports it out of range (review rv32's SUSPECTED: `g8 = if ok
/// { 300 } else { 2 }` was Unknown, and clean). Otherwise the values' one
/// type, or Unknown.
pub(crate) fn arms_type(a: Ty, b: Ty, want: &Ty) -> Ty {
    if a == b {
        return a;
    }
    let Ty::Int(t) = want else {
        return Ty::Unknown;
    };
    let fits = |v: &Ty| match v {
        Ty::IntLit(x) => Some(t.holds(*x)),
        v if v == want => Some(true),
        _ => None,
    };
    match (fits(&a), fits(&b)) {
        (Some(true), Some(true)) => want.clone(),
        (Some(false), Some(_)) => a,
        (Some(_), Some(false)) => b,
        _ => Ty::Unknown,
    }
}

impl<'a> Checker<'a, '_> {
    /// Where `e`, of type `v`, is an `if` expression (in parentheses or not)
    /// whose values have no one type: each value held in the place of type
    /// `target` alone ([`Self::value_into`]). Whether it was one.
    #[inline(never)]
    pub(crate) fn arms_into(&mut self, target: &Ty, v: &Ty, e: Expr<'a>) -> bool {
        if !matches!(v, Ty::Unknown | Ty::IntLit(_)) {
            return false;
        }
        let mut inner = e;
        while let Expr::Paren(p) = inner {
            let Some(i) = p.inner() else { return false };
            inner = i;
        }
        let Expr::If(i) = inner else { return false };
        for arm in [i.then_value(), i.else_value()].into_iter().flatten() {
            let key = self.key(arm.syntax());
            let t = self
                .out
                .expr_types
                .get(&key)
                .cloned()
                .unwrap_or(Ty::Unknown);
            self.value_into(target, &t, arm);
        }
        true
    }

    /// Types cast `c`: its operand, then the written type it converts to.
    /// Out of line, so `expr_inner`'s frame stays small (tests/depth.rs).
    #[inline(never)]
    pub(crate) fn cast(&mut self, c: CastExpr<'a>) -> Ty {
        let operand = c.operand().map(|o| (o, self.expr(o)));
        let target = c.ty().map_or(Ty::Unknown, |t| self.resolve_type(t));
        // `b?.hp as u16` would convert what may be none (review rv31 F3).
        if let Some((o, t)) = &operand
            && self.optional_result(t, *o)
        {
            return target;
        }
        if let Some((o, t)) = operand {
            self.complement_cast(o, t, &target);
        }
        target
    }

    /// Whether `lit`, of type `t`, compared with a value of type `other`,
    /// is a literal `other`'s type does not hold (the elaborator's
    /// D-LITERAL-RANGE).
    pub(crate) fn compared_value(&mut self, lit: Expr<'a>, t: &Ty, other: &Ty) -> bool {
        // An `if` of literals is judged value by value (operand_ifs.rs).
        if matches!(crate::operand_ifs::unparen(lit), Expr::If(_)) {
            return false;
        }
        if *t == Ty::FixedLit {
            return self.fixed_literal_operand(lit, t, other, Arith::Compare);
        }
        let (Ty::IntLit(v), ty) = (t.numeric(), other.numeric()) else {
            return false;
        };
        holds_int(ty, *v) == Some(false)
    }
}
