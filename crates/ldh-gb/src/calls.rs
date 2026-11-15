//! The calls a block makes beside its rows (patterns.md §7): K3's spawn
//! with its arguments, and the temporaries an `emit` keeps around its call.

use ldh_ir::lir::Operand;

use crate::EmitError;
use crate::asm::Asm;
use crate::code::{load_byte, width};

/// K3: the group's spawn routine leaves `HL` the slot, or 0 when full;
/// each argument is then stored by `ref.f` rows. The new slot waits in
/// `BC` across each operand's load, which kills only `A` and `HL`: not on
/// the stack, where a `for` body's owner fields are read (F1's `pop hl` /
/// `push hl`). `H` holds the byte while `L` is made.
pub(crate) fn spawn(a: &mut Asm, group: usize, args: &[(u16, Operand)]) -> Result<(), EmitError> {
    a.op(format!("call Spawn_G{group}"));
    if args.is_empty() {
        return Ok(());
    }
    let full = a.fresh();
    a.op("ld b, h");
    a.op("ld c, l");
    a.op("ld a, h");
    a.op("or l");
    a.op(format!("jr z, {full}"));
    for (k, o) in args {
        for i in 0..width(o) {
            load_byte(a, o, i);
            a.op("ld h, a");
            a.op("ld a, c");
            a.op(format!("add {}", k + i));
            a.op("ld l, a");
            a.op("ld a, h");
            a.op("ld h, b");
            a.op("ld [hl], a");
        }
    }
    a.label(full);
    Ok(())
}

/// The temporaries' first `n` bytes onto the stack, two a push, around an
/// `emit`'s call; [`restore_temps`] takes them back in reverse.
pub(crate) fn save_temps(a: &mut Asm, n: u8) {
    for i in (0..n).step_by(2) {
        a.op(format!("ldh a, [hT0 + {i}]"));
        a.op("ld c, a");
        if i + 1 < n {
            a.op(format!("ldh a, [hT0 + {}]", i + 1));
            a.op("ld b, a");
        }
        a.op("push bc");
    }
}

pub(crate) fn restore_temps(a: &mut Asm, n: u8) {
    let starts: Vec<u8> = (0..n).step_by(2).collect();
    for &i in starts.iter().rev() {
        a.op("pop bc");
        a.op("ld a, c");
        a.op(format!("ldh [hT0 + {i}], a"));
        if i + 1 < n {
            a.op("ld a, b");
            a.op(format!("ldh [hT0 + {}], a", i + 1));
        }
    }
}
