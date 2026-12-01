//! The track block of a `when` or waiting `every N` handler with `race` or
//! `par` branches (patterns.md Errata 181, 256; leaf MEpsbB). Its branches
//! have records of their own, walked after the handler's, and a later
//! branch's win goes back to the handler's step (Errata 35). So whether the
//! turn found the handler busy is settled once, ahead of that step, in
//! `hTrack`, and the block is called after the last branch's step, as
//! ldh-interp calls its edge once the whole turn has run.

use ldh_ir::lir::{Idle, Program, Trail, Trigger};

use crate::asm::Asm;

const FLAG: &str = "hTrack";

/// The last branch trail of trail `i`, when it is a tracked handler that
/// has any.
fn last_branch(trails: &[Trail], i: usize) -> Option<usize> {
    let t = &trails[i];
    if t.trigger == Trigger::Branch || t.track.is_none() {
        return None;
    }
    trails
        .iter()
        .rposition(|b| b.trigger == Trigger::Branch && b.script == t.script)
}

/// Whether trail `i`'s track block waits for its branches' steps.
pub(crate) fn is_late(trails: &[Trail], i: usize) -> bool {
    last_branch(trails, i).is_some()
}

/// Ahead of a late trail's step, and of the label a branch's win returns
/// to: `hTrack` is 1 when this turn finds the handler busy, its resume not
/// its idle one, and, in a `second` walk, the turn is not frozen. A and HL
/// die.
pub(crate) fn turn_start(a: &mut Asm, p: &Program, t: &Trail, second: bool) {
    let (Idle::Block(idle), Some(at)) = (t.idle, crate::code::resume_at(t)) else {
        return;
    };
    if !a.counters.iter().any(|c| c == FLAG) {
        a.counters.push(FLAG.to_owned());
    }
    let (busy, done) = (a.fresh(), a.fresh());
    let idle = crate::label(t.script, idle);
    a.op("xor a");
    a.op(format!("ldh [{FLAG}], a"));
    if second {
        crate::walk::frozen_test(a, p, t, &done);
    }
    crate::code::a1(a, at);
    a.op("ld a, [hl+]");
    a.op(format!("cp HIGH({idle})"));
    a.op(format!("jr nz, {busy}"));
    a.op("ld a, [hl]");
    a.op(format!("cp LOW({idle})"));
    a.op(format!("jr z, {done}"));
    a.label(busy);
    a.op("ld a, 1");
    a.op(format!("ldh [{FLAG}], a"));
    a.label(done);
}

/// After trail `i`'s step: when it is the last branch of a late trail whose
/// turn found it busy, that trail's track block, unless the turn killed the
/// slot. A and HL die.
pub(crate) fn turn_end(a: &mut Asm, trails: &[Trail], i: usize) {
    let Some(root) = (0..trails.len()).find(|&r| last_branch(trails, r) == Some(i)) else {
        return;
    };
    let t = &trails[root];
    let Some(track) = t.track else {
        return;
    };
    let done = a.fresh();
    a.op(format!("ldh a, [{FLAG}]"));
    a.op("and a");
    a.op(format!("jr z, {done}"));
    a.op("ld a, [de]");
    a.op("bit 6, a");
    a.op(format!("jr nz, {done}"));
    a.op(format!("call {}", crate::label(t.script, track)));
    a.label(done);
}
