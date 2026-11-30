//! A record, vector or array read below a computed index into a place of
//! its own (patterns.md Errata 465): its leaves are copied from where they
//! lie, through the value cursor, as an assignment to a place does
//! (indexed.rs ▸ `assign_chain`). Staged through temporaries first, every
//! byte past the eight in HRAM took a byte of WRAM spill in each function
//! doing it.
//!
//! Only for a destination that cannot hold a byte of the source: a new
//! local, a `ret` slot, a payload, a ring's item or a walk's copy, each a
//! place the value cannot name. The destination is never read through the
//! value cursor, and nothing runs between the cursor's setting and the
//! copy.

use ldh_ir::ast::{self, Conversion, ExprKind};
use ldh_ir::lir::Operand;

use crate::LowerError;
use crate::code::Lower;
use crate::composite::{is_array, is_composite};

impl Lower<'_> {
    /// `value`'s leaves where they lie, where it is a record, vector or
    /// array at a computed index, a row's record among them, and no read
    /// is pinned (pinned.rs); else None, for [`Lower::parts`] to give.
    pub(crate) fn computed_in_place(
        &mut self,
        value: &ast::Expr,
    ) -> Result<Option<Vec<Operand>>, LowerError> {
        let held = is_composite(&value.ty) || is_array(&value.ty);
        if self.pin_reads || !held || self.checked_ref(&value.ty) {
            return Ok(None);
        }
        let o = &value.origin;
        match &value.kind {
            ExprKind::Convert {
                conversion: Conversion::RowRecord,
                value: row,
            } => {
                return match row.ty {
                    ast::Type::Row(t, _) => self.row_in_place(t, row, None, o),
                    _ => Ok(None),
                };
            }
            ExprKind::Field { base, field } => {
                if let ast::Type::Row(t, _) = base.ty {
                    return self.row_in_place(t, base, Some(*field), o);
                }
            }
            _ => {}
        }
        match crate::indexed::chain(value) {
            Some((root, segs)) if self.computed(&segs) => {
                self.chain_in_place(root, &segs, o).map(Some)
            }
            _ => Ok(None),
        }
    }
}
