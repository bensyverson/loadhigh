//! An integer literal takes its context's type (04 §6), and two contexts
//! that did not check the value against it are checked here (review rv22,
//! leaf `1RMWGH`): a comparison's other side (03 ▸ Checking: the expected
//! type a comparison gives), so `w < 256` with a `u8` `w` is D-LITERAL-RANGE
//! rather than a test that is always true, and a checked cast, so
//! `(0 - 1) as u8` is D-LITERAL-RANGE rather than a check that always
//! fires; `as!` takes the low bits and is not checked.

use ldh_diag::Code;
use ldh_syntax::ast::{BinExpr, CastExpr, CastKind, Expr};

use crate::check::Checker;
use crate::ty::{Arith, Ty};
use crate::write::{holds_int, range_words};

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
    /// whose values have no one type, or one a literal of which the place
    /// does not hold: judges each value against the place of type
    /// `target`, as [`Self::check_value`] would the value alone, so each
    /// draws its own D-TYPE-MISMATCH, D-NARROWING or D-LITERAL-RANGE
    /// (review rv33 F2: `g = if flag { true } else { 3 }` was Unknown, and
    /// clean). Whether it did.
    #[inline(never)]
    pub(crate) fn check_arms(
        &mut self,
        target: &Ty,
        v: &Ty,
        e: Expr<'a>,
        what: &str,
        name: &str,
        stmt: ldh_syntax::ast::Node<'a>,
    ) -> bool {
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
            self.check_value(target, &t, arm, what, name, stmt);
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
            && self.optional_result(t, *o, crate::chain_misuse::Misuse::Converted)
        {
            return target;
        }
        let operand = operand.map(|(o, t)| (o, self.complement_cast(o, t, &target)));
        if let (Some((o, Ty::IntLit(v))), CastKind::Checked) = (operand, c.kind())
            && holds_int(&target, v) == Some(false)
        {
            let (ty, max) = range_words(&target);
            let d = self
                .diagnostic_at(
                    Code::LiteralRange,
                    o,
                    &[
                        ("value", o.syntax().text()),
                        ("ty", &ty),
                        ("max", &max),
                        ("place", "a cast"),
                    ],
                )
                .with_remedy(format!(
                    "write as! {ty} to take the low bits, or a value the type holds"
                ));
            crate::shadow::judge_site(&mut self.out.diags, d);
        }
        target
    }

    /// D-LITERAL-RANGE at a literal operand of comparison `b`, integer or
    /// fixed point, that the other operand's type, `l` or `r`, does not
    /// hold.
    pub(crate) fn compared_literal(&mut self, b: BinExpr<'a>, l: &Ty, r: &Ty) {
        let (Some(lhs), Some(rhs)) = (b.lhs(), b.rhs()) else {
            return;
        };
        match (l.numeric(), r.numeric()) {
            (Ty::IntLit(_) | Ty::FixedLit, _) => {
                self.compared_value(lhs, l, rhs, r);
            }
            (_, Ty::IntLit(_) | Ty::FixedLit) => {
                self.compared_value(rhs, r, lhs, l);
            }
            _ => {}
        }
    }

    /// D-LITERAL-RANGE at `lit`, of type `t`, compared with `other_e` of
    /// type `other`, where `lit` is a literal `other`'s type does not hold.
    /// Whether it reported.
    pub(crate) fn compared_value(
        &mut self,
        lit: Expr<'a>,
        t: &Ty,
        other_e: Expr<'a>,
        other: &Ty,
    ) -> bool {
        // An `if` of literals is judged value by value, each at its own
        // literal (operand_ifs.rs; review rv40 P1).
        if matches!(crate::operand_ifs::unparen(lit), Expr::If(_)) {
            return false;
        }
        let place = format!("a comparison with {}", other_e.syntax().text());
        if *t == Ty::FixedLit {
            return self.fixed_literal_operand(lit, t, other, Arith::Compare, &place);
        }
        let (Ty::IntLit(v), ty) = (t.numeric(), other.numeric().clone()) else {
            return false;
        };
        let v = *v;
        if holds_int(&ty, v) != Some(false) {
            return false;
        }
        let (name, max) = range_words(&ty);
        let mut d = self.diagnostic_at(
            Code::LiteralRange,
            lit,
            &[
                ("value", lit.syntax().text()),
                ("ty", &name),
                ("max", &max),
                ("place", &place),
            ],
        );
        // Not the catalog's `px` beside an integer (review rv34 F7).
        if let Ty::Int(it) = ty {
            d = d.with_remedy(crate::binary::int_range_remedy(v, it));
        }
        crate::shadow::judge_site(&mut self.out.diags, d);
        true
    }

    /// As [`Self::diagnostic`], spanning expression `e`.
    fn diagnostic_at(
        &self,
        code: Code,
        e: Expr<'a>,
        args: &[(&str, &str)],
    ) -> ldh_diag::Diagnostic {
        let (start, end) = e.syntax().range();
        self.diagnostic(code, start, end, args)
    }
}
