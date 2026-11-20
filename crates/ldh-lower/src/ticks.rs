//! `ticks`, the tick count (04 ▸ Tick count): the program word `wTicks`,
//! a `u32` the main loop bumps as each tick's last write, so a tick reads
//! its own number, 0 in the first tick after power-on, as the interpreter
//! counts (ldh-interp eval.rs).

use ldh_ir::lir::Operand;
use ldh_tables::Scalar;

use crate::LowerError;
use crate::code::Lower;

/// The tick count's word (statics.rs places it first among the words).
pub(crate) const TICKS: &str = "wTicks";

impl Lower<'_> {
    /// `ticks` as an operand: its word, read in place.
    pub(crate) fn ticks_operand(&self) -> Result<Operand, LowerError> {
        self.statics
            .words
            .iter()
            .find(|s| s.name == TICKS)
            .map(|s| Operand::Abs {
                address: s.address,
                ty: Scalar::U32,
            })
            .ok_or_else(|| LowerError::Internal(format!("no word {TICKS}")))
    }
}
