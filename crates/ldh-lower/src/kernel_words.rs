//! The kernels' working words that live in WRAM, not HRAM (ldh-ir
//! `lir::Kernel`; patterns.md Errata 402): each kernel the program links
//! gets its words as memory symbols, placed last, past everything else the
//! lowering placed, so no other layout moves. A kernel's words are laid out
//! in its order, never across a page (math32.asm and textfixed.asm step
//! through theirs by the low byte), and counted against WRAM with the
//! stack as the queue and the save words are.

use ldh_ir::lir::{self, Kernel};

use crate::LowerError;

/// Places the words of each kernel `p` links at the memory's end and
/// moves the end past them.
pub(crate) fn place(p: &mut lir::Program, profile: &ldh_target::Profile) -> Result<(), LowerError> {
    let page = u32::from(profile.ram_page);
    let limit = u32::from(profile.wram.end()) + 1 - u32::from(profile.stack_bytes);
    let mut at = u32::from(p.memory.end);
    for k in Kernel::ALL {
        if !k.linked(p) {
            continue;
        }
        let bytes = u32::from(k.bytes());
        if at / page != (at + bytes - 1) / page {
            at = at.div_ceil(page) * page;
        }
        if at + bytes > limit {
            return Err(crate::overrun::error(
                crate::overrun::Failed {
                    what: "a program whose state and kernels' words overrun WRAM",
                    region: "kernels' words",
                    need: bytes,
                    start: at,
                    end: u32::from(p.memory.end),
                    symbols: &p.memory.symbols,
                    at: String::new(),
                },
                profile,
            ));
        }
        for (name, bytes) in k.words() {
            p.memory.symbols.push(lir::Symbol {
                name: (*name).into(),
                address: at as u16,
                bytes: *bytes,
            });
            at += u32::from(*bytes);
        }
    }
    p.memory.end = at as u16;
    Ok(())
}
