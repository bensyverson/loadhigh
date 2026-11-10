//! Tables: each column's type is its field's in the row record, so a cell
//! written `.member` is typed by it (rulings ▸ Twenty-ninth round 1, open
//! question 40), as a construction's label types its argument.

use ldh_syntax::ast::{Cell, Expr, Item};

use crate::check::{Checker, Owner};
use crate::ty::Ty;

impl<'a> Checker<'a, '_> {
    pub fn table(&mut self, item: &Item<'a>, name: &str) {
        self.owner = Owner::Top;
        self.label = format!("table {name}");
        let record = item.table_type().map(|t| t.syntax().text());
        let fields = record.and_then(|r| self.syms.records.get(r).cloned());
        let columns: Vec<Ty> = item
            .table_columns()
            .iter()
            .map(|c| {
                fields
                    .iter()
                    .flatten()
                    .find(|f| f.name == c.text)
                    .map_or(Ty::Unknown, |f| f.ty.clone())
            })
            .collect();
        for row in item.table_rows() {
            for (i, cell) in row.cells().enumerate() {
                self.cell(cell, columns.get(i).unwrap_or(&Ty::Unknown));
            }
        }
    }

    /// A cell where its column expects `want`. Only a `.member` reads it; a
    /// single parenthesized cell is the cell inside, and the parts of a
    /// tuple cell expect nothing this part knows.
    fn cell(&mut self, cell: Cell<'a>, want: &Ty) {
        if let Some(m) = cell.member() {
            self.expr_expecting(Expr::Member(m), want);
            return;
        }
        let inner: Vec<Cell<'a>> = cell.cells().collect();
        let want = if inner.len() == 1 { want } else { &Ty::Unknown };
        for c in inner {
            self.cell(c, want);
        }
    }
}
