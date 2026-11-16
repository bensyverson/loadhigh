//! F1 (patterns.md): `for` over a slot group, its loop head and step.

use ldh_ir::lir::{Block, BlockId, Term};

use crate::asm::{Asm, hex};
use crate::code::ScriptCx;
use crate::{EmitError, label};

/// F1: FOR_INIT, the slot test and FOR_STEP, emitted with the loop's
/// first block; each `ForNext` jumps to the step.
pub(crate) fn for_pool(
    a: &mut Asm,
    cx: &ScriptCx<'_>,
    bid: BlockId,
    group: usize,
    body: BlockId,
    b: &Block,
) -> Result<(), EmitError> {
    let Term::ForPool { done, .. } = b.term else {
        unreachable!()
    };
    let slots = &cx.p.groups[group].slots;
    let stride = match slots.as_slice() {
        [_] => 0,
        [s0, s1, ..] => s1 - s0,
        [] => return Err(EmitError::Lir("an empty slot group".into())),
    };
    if slots.windows(2).any(|w| w[1] - w[0] != stride) || stride > 255 {
        return Err(EmitError::Lir(format!(
            "group {group}: slots not one stride"
        )));
    }
    let me = label(cx.sid, bid);
    let count = format!("{me}_count");
    a.op("push de");
    a.op(format!("ld de, {}", hex(slots[0])));
    a.op(format!("ld a, {}", slots.len()));
    a.op(format!("ld [{count}], a"));
    a.label(format!("{me}_test"));
    a.op("ld a, [de]");
    a.op("dec a");
    a.op("cp $3F");
    a.op(format!("jp c, {}", label(cx.sid, body)));
    a.label(format!("{me}_step"));
    a.op("ld a, e");
    a.op(format!("add {stride}"));
    a.op("ld e, a");
    let nc = a.fresh();
    a.op(format!("jr nc, {nc}"));
    a.op("inc d");
    a.label(nc);
    a.op(format!("ld hl, {count}"));
    a.op("dec [hl]");
    a.op(format!("jp nz, {me}_test"));
    a.op("pop de");
    a.op(format!("jp {}", label(cx.sid, done)));
    a.counters.push(count);
    Ok(())
}
