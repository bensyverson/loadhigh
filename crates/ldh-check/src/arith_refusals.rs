//! Two arithmetic forms 04 §6 gives no result (review rv22, leaf
//! `1RMWGH`): a scalar before a vector under `/` or `-` (rulings ▸
//! Forty-ninth round 15, question 291), D-TYPE-MISMATCH, and literal
//! arithmetic whose exact value is past 64 bits, D-LITERAL-RANGE.
//! `16 * d`, a scalar times a vector, is legal and not refused here.

use ldh_diag::Code;
use ldh_syntax::ast::{BinExpr, Expr};

use crate::check::Checker;
use crate::ty::{Arith, Ty};

impl<'a> Checker<'a, '_> {
    /// D-TYPE-MISMATCH where `b`, `l op r`, puts a scalar before a `v2` or
    /// `vel2` under `/` (at the vector: nothing divides by one) or `-` (at
    /// the scalar: `-` takes a vector on both sides). Whether it reported.
    #[inline(never)]
    pub(crate) fn scalar_before_vector(
        &mut self,
        b: BinExpr<'a>,
        l: &Ty,
        r: &Ty,
        op: Arith,
    ) -> bool {
        let scalar = matches!(
            l.numeric(),
            Ty::Int(_) | Ty::IntLit(_) | Ty::FixedLit | Ty::Fx | Ty::Px
        );
        let vector = matches!(r, Ty::V2 | Ty::Vel2);
        let (Some(lhs), Some(rhs), true) = (b.lhs(), b.rhs(), scalar && vector) else {
            return false;
        };
        let (s, v) = (lhs.syntax().text(), rhs.syntax().text());
        let d = match op {
            Arith::Div => self
                .mismatch_at(rhs, "a number", "operand of /", &r.to_string())
                .with_remedy(format!(
                    "divide the vector by the number, {v} / {s}; nothing divides a number by a vector"
                )),
            Arith::Sub => {
                let got = l.numeric().clone().defaulted().to_string();
                self.mismatch_at(lhs, &r.to_string(), "operand of -", &got)
                    .with_remedy(format!(
                        "write a vector on both sides of -, ({s}, {s}) - {v}"
                    ))
            }
            _ => return false,
        };
        self.out.diags.push(d);
        true
    }

    /// D-LITERAL-RANGE at `b`, literal arithmetic whose exact value is past
    /// 64 bits; `e` is the expression whose fold overflowed.
    #[inline(never)]
    pub(crate) fn literal_overflow(&mut self, e: Expr<'a>) {
        let d = self
            .also_diagnostic(
                Code::LiteralRange,
                e.syntax(),
                &[
                    ("value", e.syntax().text()),
                    ("ty", "64 bits"),
                    ("place", "literal arithmetic"),
                ],
            )
            .with_remedy(
                "use smaller values: arithmetic on literals alone is exact within 64 bits",
            );
        self.out.diags.push(d);
    }

    /// D-LITERAL-RANGE at `b`, two saturating literals no 32-bit type holds
    /// both of (rulings ▸ Fifty-first round 9 saturates them in the
    /// smallest type both fit; review rv32 F3).
    #[inline(never)]
    pub(crate) fn saturating_range(&mut self, b: BinExpr<'a>) {
        let d = self
            .also_diagnostic(
                Code::LiteralRange,
                b.0,
                &[
                    ("value", b.0.text()),
                    ("ty", "a 32-bit type"),
                    ("place", "saturating literal arithmetic"),
                ],
            )
            .with_remedy(
                "use values one 32-bit type holds: literals alone saturate in the smallest type holding both",
            );
        self.out.diags.push(d);
    }

    /// D-TYPE-MISMATCH at `e`: `want` expected in `place`, `got` found.
    fn mismatch_at(&self, e: Expr<'a>, want: &str, place: &str, got: &str) -> ldh_diag::Diagnostic {
        let (start, end) = e.syntax().range();
        self.diagnostic(
            Code::TypeMismatch,
            start,
            end,
            &[
                ("want", want),
                ("place", place),
                ("got", got),
                ("expr", e.syntax().text()),
            ],
        )
    }
}
