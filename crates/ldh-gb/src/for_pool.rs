//! F1 (patterns.md): `for` over a slot group, its loop head and step; and
//! for a walk whose body waits (patterns.md Errata 256), its snapshot of
//! the members live at its entry, and the park and resume of its cursor
//! in the owner's bytes around each wait.

use ldh_ir::lir::{Block, BlockId, Operand, Term};

use crate::asm::{Asm, hex};
use crate::code::{ScriptCx, a1};
use crate::{EmitError, label};

/// The widest stride: a record fits one page, so the next power of two
/// past one is at most the page (patterns.md §9).
const PAGE: u16 = 256;

/// Slot group `group`'s first slot, count and stride.
fn slots(cx: &ScriptCx<'_>, group: usize) -> Result<(u16, usize, u16), EmitError> {
    let slots = &cx.p.groups[group].slots;
    let stride = match slots.as_slice() {
        [_] => 0,
        [s0, s1, ..] => s1 - s0,
        [] => return Err(EmitError::Lir("an empty slot group".into())),
    };
    if slots.windows(2).any(|w| w[1] - w[0] != stride) || stride > PAGE {
        return Err(EmitError::Lir(format!(
            "group {group}: slots not one stride"
        )));
    }
    Ok((slots[0], slots.len(), stride))
}

/// The label of the `ForPool` block that began the walk with `body` and
/// `done`.
pub(crate) fn walk_label(
    cx: &ScriptCx<'_>,
    body: BlockId,
    done: BlockId,
) -> Result<String, EmitError> {
    let start = cx
        .blocks
        .iter()
        .position(|x| matches!(x.term, Term::ForPool { body: bb, done: dd, .. } if bb == body && dd == done))
        .ok_or_else(|| EmitError::Lir("a walk's op with no ForPool".into()))?;
    Ok(label(cx.sid, start))
}

/// F1: FOR_INIT, the slot test and FOR_STEP, emitted with the loop's
/// first block; each `ForNext` jumps to the step. With a snapshot at
/// `snap`, a live slot passes only if its generation is the one
/// [`for_snap`] found, so a member that has ended since the walk's
/// entry, and one spawned since, are skipped, as ldh-interp's walk of
/// the members live at its entry skips them (exec.rs ▸ for_step).
pub(crate) fn for_pool(
    a: &mut Asm,
    cx: &ScriptCx<'_>,
    bid: BlockId,
    group: usize,
    body: BlockId,
    b: &Block,
) -> Result<(), EmitError> {
    let Term::ForPool { done, snap, .. } = b.term else {
        unreachable!()
    };
    let (first, len, stride) = slots(cx, group)?;
    let me = label(cx.sid, bid);
    let count = format!("{me}_count");
    a.op("push de");
    a.op(format!("ld de, {}", hex(first)));
    a.op(format!("ld a, {len}"));
    a.op(format!("ld [{count}], a"));
    a.label(format!("{me}_test"));
    a.op("ld a, [de]");
    a.op("dec a");
    a.op("cp $3F");
    match snap {
        None => a.op(format!("jp c, {}", label(cx.sid, body))),
        Some(at) => {
            // The snapshot's byte for this slot, `len - count` from `at`,
            // through the base saved on the stack (a record never
            // straddles a page, patterns.md §1).
            a.op(format!("jr nc, {me}_step"));
            a.op("pop hl");
            a.op("push hl");
            a.op(format!("ld a, [{count}]"));
            a.op("ld b, a");
            a.op(format!("ld a, {}", len as u16 + at));
            a.op("sub b");
            a.op("add l");
            a.op("ld l, a");
            a.op("inc de");
            a.op("ld a, [de]");
            a.op("dec de");
            a.op("cp [hl]");
            a.op(format!("jp z, {}", label(cx.sid, body)));
        }
    }
    a.label(format!("{me}_step"));
    if stride == PAGE {
        a.op("inc d");
    } else {
        a.op("ld a, e");
        a.op(format!("add {stride}"));
        a.op("ld e, a");
        let nc = a.fresh();
        a.op(format!("jr nc, {nc}"));
        a.op("inc d");
        a.label(nc);
    }
    a.op(format!("ld hl, {count}"));
    a.op("dec [hl]");
    a.op(format!("jp nz, {me}_test"));
    a.op("pop de");
    a.op(format!("jp {}", label(cx.sid, done)));
    a.counters.push(count);
    Ok(())
}

/// `Op::ForSnap`: each slot of `group`'s generation (its byte at +1,
/// patterns.md §8, bumped as the slot is freed) into the owner's bytes
/// from `at`, less one for a slot not live, which then passes the test
/// again only once freed 255 times, the generation's own wrap.
pub(crate) fn for_snap(
    a: &mut Asm,
    cx: &ScriptCx<'_>,
    group: usize,
    at: u16,
) -> Result<(), EmitError> {
    let (first, len, stride) = slots(cx, group)?;
    let lp = a.fresh();
    a1(a, at);
    a.op(format!("ld bc, {}", hex(first)));
    a.op(format!("ld a, {len}"));
    a.op("ldh [hWide], a");
    a.label(&lp);
    a.op("ld a, [bc]");
    a.op("dec a");
    a.op("cp $3F");
    a.op("inc bc");
    a.op("ld a, [bc]");
    let live = a.fresh();
    a.op(format!("jr c, {live}"));
    a.op("dec a");
    a.label(&live);
    a.op("ld [hl+], a");
    if len > 1 && stride != 1 {
        a.op("ld a, c");
        a.op(format!("add {}", stride - 1));
        a.op("ld c, a");
        let nc = a.fresh();
        a.op(format!("jr nc, {nc}"));
        a.op("inc b");
        a.label(nc);
    }
    a.op("ldh a, [hWide]");
    a.op("dec a");
    a.op("ldh [hWide], a");
    a.op(format!("jr nz, {lp}"));
    Ok(())
}

/// `Op::ForIndex`: the slot number of the member the walk is on, its
/// length less the walk's remaining count (`for_pool` counts down from the
/// length, one a slot, dead ones included).
pub(crate) fn for_index(
    a: &mut Asm,
    cx: &ScriptCx<'_>,
    dst: &Operand,
    body: BlockId,
    done: BlockId,
) -> Result<(), EmitError> {
    let me = walk_label(cx, body, done)?;
    let Term::ForPool { group, .. } = cx
        .blocks
        .iter()
        .find(|x| matches!(x.term, Term::ForPool { body: bb, done: dd, .. } if bb == body && dd == done))
        .ok_or_else(|| EmitError::Lir("a walk's op with no ForPool".into()))?
        .term
    else {
        unreachable!()
    };
    let (_, len, _) = slots(cx, group)?;
    a.op(format!("ld a, [{me}_count]"));
    a.op("ld b, a");
    a.op(format!("ld a, {len}"));
    a.op("sub b");
    crate::code::store_byte(a, dst, 0)
}

/// `Op::ForPark`: the item's address and the walk's count into the
/// owner's bytes from `at`, the saved base back in `DE`.
pub(crate) fn for_park(
    a: &mut Asm,
    cx: &ScriptCx<'_>,
    body: BlockId,
    done: BlockId,
    at: u16,
) -> Result<(), EmitError> {
    let me = walk_label(cx, body, done)?;
    a.op("ld b, d");
    a.op("ld c, e");
    a.op("pop de");
    a1(a, at);
    a.op("ld [hl], c");
    a.op("inc l");
    a.op("ld [hl], b");
    a.op("inc l");
    a.op(format!("ld a, [{me}_count]"));
    a.op("ld [hl], a");
    Ok(())
}

/// `Op::ForResume`: the base saved again, the walk's count and item
/// taken up from the bytes [`for_park`] stored.
pub(crate) fn for_resume(
    a: &mut Asm,
    cx: &ScriptCx<'_>,
    body: BlockId,
    done: BlockId,
    at: u16,
) -> Result<(), EmitError> {
    let me = walk_label(cx, body, done)?;
    a1(a, at);
    a.op("ld a, [hl+]");
    a.op("ld c, a");
    a.op("ld a, [hl+]");
    a.op("ld b, a");
    a.op("ld a, [hl]");
    a.op(format!("ld [{me}_count], a"));
    a.op("push de");
    a.op("ld d, b");
    a.op("ld e, c");
    Ok(())
}
