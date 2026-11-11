//! Tables: each column's type is its field's in the row record, so a cell
//! written `.member` is typed by it (rulings ▸ Twenty-ninth round 1, open
//! question 40), as a construction's label types its argument. A column of
//! a union with a payload is D-TABLE-PAYLOAD-UNION, since a cell takes no
//! call (rulings ▸ Fortieth round 13).

use ldh_diag::Code;
use ldh_syntax::ast::{Cell, Expr, Item};

use crate::check::{Checker, Owner};
use crate::ty::Ty;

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
            let payload = self.has_payload(&ty);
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
        for row in item.table_rows() {
            for (i, cell) in row.cells().enumerate() {
                let quiet = refused.get(i).copied().unwrap_or(false);
                let was = std::mem::replace(&mut self.quiet_payload, quiet);
                self.cell(cell, columns.get(i).unwrap_or(&Ty::Unknown));
                self.quiet_payload = was;
            }
        }
    }

    /// Whether `ty` is a union one of whose variants has a payload.
    fn has_payload(&self, ty: &Ty) -> bool {
        let Ty::Union(u) = ty else { return false };
        self.syms
            .unions
            .get(u.as_str())
            .is_some_and(|vs| vs.iter().any(|v| !v.fields.is_empty()))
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
