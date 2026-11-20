//! A call's argument passed by address whose place is read through a
//! scratch word (review rv167 F1; patterns.md Errata 221).

use ldh_ir::ast::Origin;
use ldh_ir::lir::{Op, Operand};
use ldh_tables::Scalar;

use crate::LowerError;
use crate::calls::Store;
use crate::code::Lower;

impl Lower<'_> {
    /// The store of `of`'s address into the pointer at `at`. Where `of` is
    /// read through a scratch word that a later argument may set again (a
    /// cursor, indexed.rs, or `wRefAt`, refs.rs), its address is taken now,
    /// into a temporary (review rv167 F1: two `&` elements at computed
    /// indexes both pointed at the second); else at the stores.
    pub(crate) fn address_store(
        &mut self,
        at: u16,
        of: Operand,
        o: &Origin,
    ) -> Result<Store, LowerError> {
        let Operand::Ind { ptr, offset, .. } = of else {
            return Ok(Store::Addr(at, of));
        };
        if !self.scratch_ptr(ptr) {
            return Ok(Store::Addr(at, of));
        }
        let t = self.temp_of(Scalar::U16, o)?;
        let word = Operand::Abs {
            address: ptr,
            ty: Scalar::U16,
        };
        self.op(
            o,
            if offset == 0 {
                Op::Copy {
                    dst: t.clone(),
                    src: word,
                }
            } else {
                Op::Bin {
                    op: ldh_ir::lir::Arith::Add,
                    dst: t.clone(),
                    a: word,
                    b: Operand::Imm {
                        value: i64::from(offset),
                        ty: Scalar::U16,
                    },
                }
            },
        );
        let dst = Operand::Abs {
            address: at,
            ty: Scalar::U16,
        };
        Ok(Store::Copy(vec![dst], vec![t]))
    }

    /// Whether `ptr` is a scratch word many places' reads go through: a
    /// cursor, or `wRefAt`.
    pub(crate) fn scratch_ptr(&self, ptr: u16) -> bool {
        self.statics
            .cursors
            .is_some_and(|(p, v)| ptr == p || ptr == v)
            || self
                .statics
                .words
                .iter()
                .any(|w| w.name == crate::refs::REF_AT && w.address == ptr)
    }
}
