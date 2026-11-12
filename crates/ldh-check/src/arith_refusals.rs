//! Two arithmetic forms 04 §6 gives no result (review rv22, leaf
//! `1RMWGH`): a scalar before a vector under `/` or `-` (rulings ▸
//! Forty-ninth round 15, question 291), D-TYPE-MISMATCH, and literal
//! arithmetic whose exact value is past 64 bits, D-LITERAL-RANGE.
//! `16 * d`, a scalar times a vector, is legal and not refused here.

use ldh_diag::Code;
use ldh_syntax::ast::{BinExpr, Expr};

use crate::check::Checker;
use crate::ty::{Arith, Ty};

/// The remedy for [`Checker::vector_operand`]: `wrong`, an operand of `op`
/// (its text `s`, on the left where `left`) beside `o`, should be the vector `want`
/// (None: a number). Under `+`, `-`, `==`, `!=` and their compound forms
/// it writes the scalar as a vector, `pos + (n, n)`.
pub(crate) fn vector_remedy(
    op: &str,
    (s, o): (&str, &str),
    left: bool,
    want: &Option<Ty>,
) -> String {
    if want.is_none() {
        return "scale a vector by a number: nothing multiplies or divides two vectors".to_owned();
    }
    if !matches!(op, "+" | "-" | "==" | "!=" | "+=" | "-=") {
        return "a vector takes * and / by a number, and + and - with a vector".to_owned();
    }
    let pair = format!("({s}, {s})");
    let expr = if left {
        format!("{pair} {op} {o}")
    } else {
        format!("{o} {op} {pair}")
    };
    format!("write a vector on both sides of {op}, {expr}")
}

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
        crate::shadow::judge_site(&mut self.out.diags, d);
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
        crate::shadow::judge_site(&mut self.out.diags, d);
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
        crate::shadow::judge_site(&mut self.out.diags, d);
    }

    /// D-TYPE-MISMATCH at `wrong`, an operand of `op` beside a vector that
    /// the operator does not take with one (04 §6: a vector takes `*` and
    /// `/` by a number, and `+`, `-` and a comparison with a vector; review
    /// rv34 F5): `want` is the vector it should be (None: a number), `got`
    /// its type.
    #[inline(never)]
    pub(crate) fn vector_operand(
        &mut self,
        wrong: Expr<'a>,
        op: &str,
        (want, got): (Option<&Ty>, &Ty),
        fix: String,
    ) {
        let want = want.map_or("a number".to_owned(), Ty::to_string);
        let got = got.clone().defaulted().to_string();
        let d = self
            .mismatch_at(wrong, &want, &format!("operand of {op}"), &got)
            .with_remedy(fix);
        crate::shadow::judge_site(&mut self.out.diags, d);
    }

    /// D-LITERAL-RANGE at integer literal `lit`, which its fixed-point
    /// partner of type `ty` does not hold, in `place` (04 §6, the literal
    /// row, Revision 87; review rv34 F6). The catalog's remedy fits `fx`
    /// ("use px"); `px` holds every smaller value.
    #[inline(never)]
    pub(crate) fn literal_beside_fixed(&mut self, lit: Expr<'a>, ty: &Ty, place: &str) {
        let (name, max) = crate::write::range_words(ty);
        let d = self.diagnostic_at_expr(
            Code::LiteralRange,
            lit,
            &[
                ("value", lit.syntax().text().trim()),
                ("ty", &name),
                ("max", &max),
                ("place", place),
            ],
        );
        let d = if *ty == Ty::Px {
            d.with_remedy("use a value px holds")
        } else {
            d
        };
        crate::shadow::judge_site(&mut self.out.diags, d);
    }

    fn diagnostic_at_expr(
        &self,
        code: Code,
        e: Expr<'a>,
        args: &[(&str, &str)],
    ) -> ldh_diag::Diagnostic {
        let (start, end) = e.syntax().range();
        self.diagnostic(code, start, end, args)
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
