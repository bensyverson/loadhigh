//! A `recycle` pool's spawn order and its replacing spawn (04 ▸ 3 ▸
//! Recycling pools; leaf aDB6to), for each group the LIR gives an
//! [`SlotGroup::order`]: a count byte, then each member's slot index,
//! oldest first, in one page. A spawn appends its slot's index, phase 5's
//! free and a replacement drop it, a scene start empties it, and
//! `Recycle_G<g>` ([`Op::Recycle`](ldh_ir::lir::Op::Recycle)) frees the
//! oldest member of a full pool, as phase 5 frees a killed one.

use ldh_ir::lir::{Program, SlotGroup};

use crate::asm::{Asm, hex};

/// Whether some group keeps a spawn order.
fn any(p: &Program) -> bool {
    p.groups.iter().any(|g| g.order.is_some())
}

/// In `Spawn_G<g>_<i>`, after the slot is started: slot `i` appended to
/// the group's order. A and HL die.
pub(crate) fn append(a: &mut Asm, group: &SlotGroup, i: usize) {
    let Some(order) = group.order else { return };
    a.op(format!("ld hl, {}", hex(order)));
    a.op("ld a, [hl]");
    a.op("inc [hl]");
    // The order lies in one page, so its low byte alone moves.
    a.op(format!("add LOW({})", hex(order + 1)));
    a.op("ld l, a");
    a.op(format!("ld [hl], {i}"));
}

/// In phase 5, after slot `i` of `group` is freed: its index dropped from
/// the group's order. A, B, C and HL die.
pub(crate) fn drop_freed(a: &mut Asm, group: &SlotGroup, i: usize) {
    let Some(order) = group.order else { return };
    a.op(format!("ld a, {i}"));
    a.op(format!("ld hl, {}", hex(order)));
    a.op("call OrderDrop");
}

/// In `SceneStart_<s>`: each of the scene's groups' orders emptied, before
/// its map's legend spawns fill them. A dies.
pub(crate) fn scene_start(a: &mut Asm, p: &Program, si: usize) {
    let mut cleared = false;
    for &g in &p.scenes[si].groups {
        let Some(order) = p.groups[g].order else {
            continue;
        };
        if !cleared {
            a.op("xor a");
            cleared = true;
        }
        a.op(format!("ld [{}], a", hex(order)));
    }
}

/// `Recycle_G<g>`: returns at once while a slot is free; else the oldest
/// member's waiting trails aborted through their abort entries, then its
/// slot freed (its kind byte 0, its generation bumped, the bit of
/// every suspend site of its kind it issued cleared, as phase 5 frees a
/// killed slot) and its index dropped from the order. A, B, C and HL die.
pub(crate) fn routine(a: &mut Asm, p: &Program, g: usize) {
    let group = &p.groups[g];
    let Some(order) = group.order else { return };
    a.label(format!("Recycle_G{g}"));
    for slot in &group.slots {
        a.op(format!("ld a, [{}]", hex(*slot)));
        a.op("and a");
        a.op("ret z");
    }
    a.op(format!("ld a, [{}]", hex(order + 1)));
    let last = group.slots.len() - 1;
    for i in 0..last {
        a.op(format!("cp {i}"));
        a.op(format!("jp z, Recycle_G{g}_{i}"));
    }
    a.op(format!("jp Recycle_G{g}_{last}"));
    let sites = crate::lifecycle::kind_sites(p, group.kind);
    let aborts = crate::races::trails_aborted(&p.kinds[group.kind].trails);
    for (i, &slot) in group.slots.iter().enumerate() {
        a.label(format!("Recycle_G{g}_{i}"));
        if !aborts.is_empty() {
            // The replaced member's waiting trails are aborted first,
            // their `finally` bodies run with its fields (ldh-interp
            // replaced.rs ▸ recycle). The spawner is mid-turn, its
            // `let`s in the HRAM temporaries the abort entries also use,
            // so all eight are kept; its spill area is its own (the
            // spawner is never this kind's code: code_waits.rs refuses a
            // spawn its members' code reaches).
            crate::calls::save_temps(a, crate::TEMP_BYTES);
            crate::races::abort_calls(a, &aborts, slot);
            crate::calls::restore_temps(a, crate::TEMP_BYTES);
        }
        a.op(format!("ld hl, {}", hex(slot)));
        a.op("xor a");
        a.op("ld [hl+], a");
        a.op("inc [hl]");
        crate::lifecycle::clear_sites(a, p, &sites, slot);
        a.op(format!("ld a, {i}"));
        a.op(format!("ld hl, {}", hex(order)));
        a.op("jp OrderDrop");
    }
}

/// `OrderDrop`, once, when some group keeps an order: slot index A
/// dropped from the order whose count byte HL addresses, the later
/// indices moved up one. Every taken slot of the group is in its order.
/// A, B, C and HL die.
pub(crate) fn order_drop(a: &mut Asm, p: &Program) {
    if !any(p) {
        return;
    }
    let (find, found, shift) = (a.fresh(), a.fresh(), a.fresh());
    a.label("OrderDrop");
    a.op("ld c, a");
    a.op("ld a, [hl]");
    a.op("and a");
    a.op("ret z");
    a.op("ld b, a");
    a.op("dec [hl]");
    a.label(&find);
    a.op("inc l");
    a.op("ld a, [hl]");
    a.op("cp c");
    a.op(format!("jr z, {found}"));
    a.op("dec b");
    a.op(format!("jr nz, {find}"));
    a.op("ret");
    a.label(&found);
    a.op("dec b");
    a.op("ret z");
    a.label(&shift);
    a.op("inc l");
    a.op("ld a, [hl-]");
    a.op("ld [hl+], a");
    a.op("dec b");
    a.op(format!("jr nz, {shift}"));
    a.op("ret");
}
