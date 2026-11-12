//! Tables: each column's type is its field's in the row record, so a cell
//! written `.member` is typed by it (rulings ▸ Twenty-ninth round 1, open
//! question 40), as a construction's label types its argument. A column of
//! a union with a payload is D-TABLE-PAYLOAD-UNION, since a cell takes no
//! call (rulings ▸ Fortieth round 13).

use ldh_diag::Code;
use ldh_syntax::TokenKind;
use ldh_syntax::ast::{Cell, Expr, Item};

use crate::check::{Checker, Owner};
use crate::ty::{IntTy, Ty};

impl<'a> Checker<'a, '_> {
    pub fn table(&mut self, item: &Item<'a>, name: &str) {
        self.owner = Owner::Top;
        self.label = format!("table {name}");
        let record = item.table_type().map(|t| t.syntax().text());
        let fields = record.and_then(|r| self.syms.records.get(r).cloned());
        let mut columns: Vec<Ty> = Vec::new();
        let mut refused: Vec<bool> = Vec::new();
        for c in item.table_columns() {
            let ty = fields
                .iter()
                .flatten()
                .find(|f| f.name == c.text)
                .map_or(Ty::Unknown, |f| f.ty.clone());
            let payload = matches!(&ty, Ty::Union(u) if self.union_has_payload(u));
            if payload {
                let tytext = ty.to_string();
                self.report(
                    Code::TablePayloadUnion,
                    c.token.start,
                    c.token.end(),
                    &[("column", c.text), ("table", name), ("ty", &tytext)],
                );
            }
            columns.push(ty);
            refused.push(payload);
        }
        let names = item.table_columns();
        for row in item.table_rows() {
            for (i, cell) in row.cells().enumerate() {
                let quiet = refused.get(i).copied().unwrap_or(false);
                let want = columns.get(i).unwrap_or(&Ty::Unknown);
                self.cell(cell, want, quiet);
                if let (Ty::Int(t), Some(c)) = (want, names.get(i)) {
                    self.fixed_cell(cell, *t, c.text, name);
                }
            }
        }
    }

    /// D-TYPE-MISMATCH where cell `cell` of column `column` of table
    /// `table`, an integer `t` column, holds a fixed-point literal (rulings
    /// ▸ Forty-seventh round 12, question 213); its remedy is an integer.
    fn fixed_cell(&mut self, cell: Cell<'a>, t: IntTy, column: &str, table: &str) {
        let mut kinds = cell.0.tokens().map(|k| k.kind);
        let fixed = matches!(
            (kinds.next(), kinds.next(), kinds.next()),
            (Some(TokenKind::Fixed), None, _)
                | (Some(TokenKind::Minus), Some(TokenKind::Fixed), None)
        );
        if !fixed {
            return;
        }
        let text = cell.0.text().trim();
        let (start, end) = cell.0.range();
        let (want, place) = (t.to_string(), format!("column {column} of {table}"));
        let d = self
            .diagnostic(
                Code::TypeMismatch,
                start,
                end,
                &[
                    ("want", &want),
                    ("place", &place),
                    ("got", "fx"),
                    ("expr", text),
                ],
            )
            .with_remedy(crate::mismatch::literal_remedy(text));
        self.out.diags.push(d);
    }

    /// A cell where its column expects `want`. Only a `.member` reads it; a
    /// single parenthesized cell is the cell inside, and the parts of a
    /// tuple cell expect nothing this part knows. Where the column is
    /// refused (`quiet`), the member's missing payload says nothing more.
    fn cell(&mut self, cell: Cell<'a>, want: &Ty, quiet: bool) {
        if let Some(m) = cell.member() {
            if quiet {
                self.expr_quietly(Expr::Member(m), want);
            } else {
                self.expr_expecting(Expr::Member(m), want);
            }
            return;
        }
        let inner: Vec<Cell<'a>> = cell.cells().collect();
        let want = if inner.len() == 1 { want } else { &Ty::Unknown };
        for c in inner {
            self.cell(c, want, quiet);
        }
    }

    /// `r.hp = 3` where local `r` (named `name`) is a table's row: the
    /// write reaches the table, in ROM. A `let` or `var` that holds a row
    /// can hold a copy instead (question 330), so its remedy says how.
    #[inline(never)]
    pub(crate) fn row_local_write(
        &mut self,
        p: ldh_syntax::ast::Place<'a>,
        name: &str,
        l: &crate::check::Local,
    ) -> Ty {
        let text = p.0.text().trim();
        let (start, end) = p.0.range();
        let mut d = self.diagnostic(Code::RomWrite, start, end, &[("place", text)]);
        if let (Ty::Row(table, _), crate::check::LocalKind::Let | crate::check::LocalKind::Var) =
            (&l.ty, l.kind)
            && let Some(t) = self.syms.tables.get(table.as_str())
        {
            d = d.with_remedy(format!(
                "write var {name}: {} where {name} is declared, so it holds a copy of the row",
                t.row
            ));
        }
        self.out.diags.push(d);
        let segs = p.segments();
        self.walk_segments(l.ty.clone(), &segs, text, start, false);
        Ty::Unknown
    }
}
