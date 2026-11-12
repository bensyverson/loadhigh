//! A table's row compared with an integer literal, `r == 1` (rulings ▸
//! Fiftieth round 5, question 333): D-TYPE-MISMATCH at the literal, since
//! a row is never made by a literal (rulings ▸ Forty-eighth round 21) and
//! a comparison with one is the same mistake as an assignment of one. The
//! remedy names a row, which says which row is meant.

use ldh_diag::Code;
use ldh_syntax::ast::BinExpr;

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
        let (row, table, lit, other) = match (l, r) {
            (row @ Ty::Row(t, _), Ty::IntLit(_)) => (row, t, rhs, lhs),
            (Ty::IntLit(_), row @ Ty::Row(t, _)) => (row, t, lhs, rhs),
            _ => return false,
        };
        let first = self
            .syms
            .tables
            .get(table.as_str())
            .and_then(|t| t.names.first().copied())
            .unwrap_or("…");
        let (o, n) = (other.syntax().text(), lit.syntax().text());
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
            .with_remedy(format!("compare with a row name: {o} == {table}.{first}"));
        self.out.diags.push(d);
        true
    }
}
