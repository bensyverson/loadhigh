//! A table's row compared with an integer literal, `r == 1` (rulings ▸
//! Fiftieth round 5, question 333): D-TYPE-MISMATCH at the literal, since
//! a row is never made by a literal (rulings ▸ Forty-eighth round 21) and
//! a comparison with one is the same mistake as an assignment of one. The
//! remedy keeps the author's operator and operands where they stand (review
//! rv28 F9): it compares the number, `r as u8 == 1` (03 ▸ Arrays: a row is
//! its place in the table from 0), and for `==` or `!=` the row that
//! number names, `r == foes.B`, or a row name where none has that number.

use ldh_diag::Code;
use ldh_syntax::ast::{BinExpr, BinOp};

use crate::check::Checker;
use crate::ty::Ty;

impl<'a> Checker<'a, '_> {
    /// D-TYPE-MISMATCH where comparison `b`, typed `l` and `r`, puts a row
    /// beside an integer literal. Whether it reported.
    #[inline(never)]
    pub(crate) fn row_beside_literal(&mut self, b: BinExpr<'a>, l: &Ty, r: &Ty) -> bool {
        let (Some(lhs), Some(rhs)) = (b.lhs(), b.rhs()) else {
            return false;
        };
        let (row, table, lit, value, other) = match (l, r) {
            (row @ Ty::Row(t, _), Ty::IntLit(v)) => (row, t, rhs, *v, lhs),
            (Ty::IntLit(v), row @ Ty::Row(t, _)) => (row, t, lhs, *v, rhs),
            _ => return false,
        };
        let row_left = matches!(l, Ty::Row(..));
        let (o, n) = (other.syntax().text().trim(), lit.syntax().text().trim());
        let remedy = self.row_literal_remedy(b, table, row_left, o, n, value);
        let place = format!("a comparison with {o}");
        let (start, end) = lit.syntax().range();
        let d = self
            .diagnostic(
                Code::TypeMismatch,
                start,
                end,
                &[
                    ("want", &row.to_string()),
                    ("place", &place),
                    ("got", n),
                    ("expr", n),
                ],
            )
            .with_remedy(remedy);
        crate::shadow::judge_site(&mut self.out.diags, d);
        true
    }

    /// The remedy for comparison `b` of row `o` of `table` (on the left
    /// when `row_left`) with literal `n`, valued `value`.
    fn row_literal_remedy(
        &self,
        b: BinExpr<'a>,
        table: &str,
        row_left: bool,
        o: &str,
        n: &str,
        value: i64,
    ) -> String {
        let op = b.op_token().map_or("", |t| t.text(b.0.source));
        let sig = self.syms.tables.get(table);
        // A row is an integer as `arr.Index` is: a `u8` up to 256 rows.
        let int = if sig.and_then(|t| t.rows).is_some_and(|n| n > 256) {
            "u16"
        } else {
            "u8"
        };
        // Wide enough for the literal too, so the number form checks once
        // written (review rv29 F4): `r as u16 == 300`.
        let int = match value {
            v if v > i64::from(u16::MAX) => "u32",
            v if v > i64::from(u8::MAX) => "u16",
            _ => int,
        };
        let ordered = |a: &str, z: &str| {
            if row_left {
                format!("{a} {op} {z}")
            } else {
                format!("{z} {op} {a}")
            }
        };
        let number = ordered(&format!("{o} as {int}"), n);
        let equality = matches!(b.op(), Some(BinOp::Eq | BinOp::Ne));
        let names = sig.map(|t| t.names.as_slice()).unwrap_or_default();
        if value < 0 {
            // `r as u8 == -1` is refused too: no number form is offered.
            let from_zero = ordered(&format!("{o} as {int}"), "0");
            return match names.first() {
                Some(first) if equality => format!(
                    "a row's number is never negative: compare a row name, such as {}",
                    ordered(o, &format!("{table}.{first}"))
                ),
                _ => format!("a row's number is never negative: compare it from 0, as {from_zero}"),
            };
        }
        if !equality {
            return format!("compare the number: {number}");
        }
        let named = usize::try_from(value).ok().and_then(|i| names.get(i));
        match (named, names.first()) {
            (Some(row), _) => format!(
                "compare the number, {number}, or the row it numbers, {}",
                ordered(o, &format!("{table}.{row}"))
            ),
            (None, Some(first)) => format!(
                "{table} has no row {value}: compare a row name, such as {}, or the number, {number}",
                ordered(o, &format!("{table}.{first}"))
            ),
            (None, None) => format!("compare the number: {number}"),
        }
    }
}
