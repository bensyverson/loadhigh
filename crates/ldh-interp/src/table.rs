//! Tables (03 ▸ Tables): a ROM array of the row record, with named rows.
//! A table's name reads as the array of its rows' records (part 12
//! Revision 108), a row (`t.Row`) is its index, and a row's record is
//! made from its cells each time it is read, as the ROM reads its row out
//! of ROM: cells are constants (a literal, a member, a top-level `let`),
//! so every read gives the same record, and the table is never written
//! (D-ROM-WRITE).

use ldh_ir::ast::{TableId, Type};
use ldh_tables::Scalar;

use crate::error::{DebugCheck, R, Unsupported};
use crate::exec::Exec;
use crate::trail::Env;
use crate::value::{MISTYPED, Storage, Val};

impl<'a> Exec<'_, 'a> {
    /// Table `t` as a value: its rows' records in row order.
    pub(crate) fn table(&mut self, t: TableId, at: &str) -> R<Val> {
        let rows = self.model.typed.tables[t.index()].rows.len();
        let mut out = Vec::with_capacity(rows);
        for r in 0..rows {
            out.push(self.row_record(t, r, at)?);
        }
        Ok(Val::Array(out))
    }

    /// Row `i` of table `t`'s record; an `i` past the rows (a plain
    /// integer subscript) is the bounds check an array's is.
    pub(crate) fn table_row(&mut self, t: TableId, i: i64, at: &str) -> R<Val> {
        let len = self.model.typed.tables[t.index()].rows.len();
        match usize::try_from(i).ok().filter(|&r| r < len) {
            Some(r) => self.row_record(t, r, at),
            None => Err(DebugCheck::Bounds { index: i, len }.into()),
        }
    }

    /// The record row `r` of table `t` holds: each field its column's
    /// cell, or, for a field no column names, its default, else its zero
    /// (unreachable: the checker refuses a table whose columns leave out a
    /// field with no default, rulings ▸ Eighty-eighth round 12, question 530).
    fn row_record(&mut self, t: TableId, r: usize, at: &str) -> R<Val> {
        let typed = self.model.typed;
        let decl = &typed.tables[t.index()];
        let record = &typed.records[decl.record.index()];
        let row = &decl.rows[r];
        let mut fields = Vec::with_capacity(record.fields.len());
        for (fi, f) in record.fields.iter().enumerate() {
            let cell = decl
                .columns
                .iter()
                .position(|c| c.index() == fi)
                .and_then(|j| row.cells.get(j));
            // A cell and a default are elaborated in the declaration's
            // scope, with no locals.
            let v = match (cell, &f.default) {
                (Some(e), _) | (None, Some(e)) => self.value(e, &mut Env::default(), 0)?,
                (None, None) => Storage::of_type(&f.ty, typed, at)?.zero(),
            };
            fields.push(v);
        }
        Ok(Val::Record(fields))
    }

    /// The record a value of row type `ty` stands for (03 ▸ Tables: a row
    /// reads its row record's fields, and stands for its record where the
    /// record is expected).
    pub(crate) fn record_of_row(&mut self, v: &Val, ty: &Type, at: &str) -> R<Val> {
        match (v, ty) {
            (Val::Num(n), Type::Row(t, _)) => self.table_row(*t, n.raw(), at),
            _ => Err(Unsupported::new(MISTYPED, at).into()),
        }
    }
}

/// The integer a row of table `t` is: a `u8` for up to 256 rows, a `u16`
/// past that (03 ▸ Tables), the width the typed AST's `Row` type gives.
pub(crate) fn row_scalar(typed: &ldh_ir::ast::Program, t: TableId) -> Scalar {
    if typed.tables[t.index()].rows.len() <= 256 {
        Scalar::U8
    } else {
        Scalar::U16
    }
}
