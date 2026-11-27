//! The tracker's fourth rewrite (track.rs; leaf mvgVEu,
//! project/2026-11-27-typed-backend-design.md ▸ Step 4.2): a constant
//! loaded into `A` where the facts the walk carried say `A` holds it.

use super::{A, State, V, number, switches};
use crate::sm83::{Item, Mnemonic, Operand, R8};

/// With Switches::a_holds, `ld a, n` where `A` already holds `n` is
/// dropped, and so is `xor a` where `A` holds 0 and the flags it sets are
/// not read. Neither changes what is known, so `s` is left as it
/// is. Returns the items covered (one) when the head is dropped.
/// `may_change(n)` says whether the first `n` items may be replaced, and
/// `live(n, a)` whether `A` (`a`) or the flags are live before item `n`.
pub(super) fn a_holds(
    s: &State,
    items: &[Item],
    may_change: impl Fn(usize) -> bool,
    live: impl Fn(usize, bool) -> bool,
) -> Option<usize> {
    if !switches().a_holds {
        return None;
    }
    let Some(Item::Insn(insn)) = items.first() else {
        return None;
    };
    let (n, sets_flags) = match (insn.op, insn.x.as_ref(), insn.y.as_ref()) {
        (Mnemonic::Ld, Some(Operand::R8(R8::A)), Some(src)) => (number(src)?, false),
        (Mnemonic::Xor, Some(Operand::R8(R8::A)), None) => (0, true),
        _ => return None,
    };
    let held = s.r[A] == V::Const(n as u8) && (0..=0xFF).contains(&n);
    (held && (!sets_flags || !live(1, false)) && may_change(1)).then_some(1)
}
