//! The kernels whose working words are WRAM's (ldh-ir `lir::Kernel`;
//! patterns.md Errata 402): ldh-lower places their words as memory
//! symbols, which lib.rs ▸ memory labels as it labels the state, and each
//! kernel's asm reads them by name with `ld`.

use ldh_ir::lir::{Kernel, Program};

use crate::EmitError;

/// Refuses a program that links a kernel whose words are WRAM's and lacks
/// one of them, by name: its assembly would fail to link on the label.
pub(crate) fn check(p: &Program) -> Result<(), EmitError> {
    for k in Kernel::ALL.into_iter().filter(|k| k.linked(p)) {
        for (name, bytes) in k.words() {
            if !p.memory.symbol(name).is_some_and(|s| s.bytes == *bytes) {
                return Err(EmitError::Lir(format!(
                    "no {name} of {bytes} bytes for {k:?}'s words"
                )));
            }
        }
    }
    Ok(())
}
