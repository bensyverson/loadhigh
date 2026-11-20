//! `race`'s rows (patterns.md T12, T13; Errata 24, 35): the fork stores
//! each later branch's resume, the winner nulls the losers' records, and a
//! later winner sends the walk back to the parent's turn for the join;
//! and phase 5's calls of the trails' abort entries (Errata 179).

use ldh_ir::lir::{BlockId, Program, Shape, Trail};

use crate::asm::{Asm, hex};
use crate::code::{ScriptCx, a1, resume_at};
use crate::{EmitError, label};

/// The owner's trail `j`, which a `race` names.
fn owner_trail<'p>(cx: &ScriptCx<'p>, j: usize) -> Result<&'p Trail, EmitError> {
    cx.owner_trails
        .get(j)
        .ok_or_else(|| EmitError::Lir(format!("{}: a race names no trail {j}", cx.name)))
}

/// T12: each later branch's record resumes at its first block. A null T
/// record's timer is already 0 (§8), so it is not stored.
pub(crate) fn fork(
    a: &mut Asm,
    cx: &ScriptCx<'_>,
    branches: &[(usize, BlockId)],
) -> Result<(), EmitError> {
    for &(j, entry) in branches {
        let at = resume_at(owner_trail(cx, j)?)
            .ok_or_else(|| EmitError::Lir(format!("{}: a race branch with no record", cx.name)))?;
        let l = label(cx.sid, entry);
        a1(a, at);
        a.op(format!("ld [hl], HIGH({l})"));
        a.op("inc l");
        a.op(format!("ld [hl], LOW({l})"));
    }
    Ok(())
}

/// T13: each record nulled; a T record's timer zeroed with its resume.
pub(crate) fn abort(a: &mut Asm, cx: &ScriptCx<'_>, trails: &[usize]) -> Result<(), EmitError> {
    for &j in trails {
        let t = owner_trail(cx, j)?;
        let rec = t
            .record
            .ok_or_else(|| EmitError::Lir(format!("{}: a race trail with no record", cx.name)))?;
        a1(a, rec);
        if t.shape == Shape::T {
            a.op("xor a");
            a.op("ld [hl+], a");
            a.op("ld [hl+], a");
            a.op("ld [hl], a");
        } else {
            a.op("ld [hl], 0");
        }
    }
    Ok(())
}

/// Errata 35: a later branch won. The parent trail's record resumes at
/// `join` (a T record's timer zeroed, as T13 nulls it), `hRejoin` is set,
/// and the turn ends; the walk's test after the branch's turn sees the
/// flag and goes back to the parent's turn (walk.rs ▸ rejoin_test).
pub(crate) fn rejoin(
    a: &mut Asm,
    cx: &ScriptCx<'_>,
    trail: usize,
    join: &str,
) -> Result<(), EmitError> {
    let t = owner_trail(cx, trail)?;
    let rec = t
        .record
        .ok_or_else(|| EmitError::Lir(format!("{}: a race parent with no record", cx.name)))?;
    a1(a, rec);
    if t.shape == Shape::T {
        a.op("xor a");
        a.op("ld [hl+], a");
        a.op("ld [hl+], a");
    }
    a.op(format!("ld [hl], HIGH({join})"));
    a.op("inc l");
    a.op(format!("ld [hl], LOW({join})"));
    a.op("ld a, 1");
    a.op("ldh [hRejoin], a");
    a.op("ret");
    Ok(())
}

/// The trails of `trails` with an abort entry (patterns.md Errata 179),
/// in the order an abort runs them: handlers in declaration order, then
/// the main script (ldh-interp lifecycle.rs ▸ abort_trails).
pub(crate) fn trails_aborted(trails: &[Trail]) -> Vec<(usize, ldh_ir::lir::BlockId)> {
    let main = |t: &Trail| matches!(t.trigger, ldh_ir::lir::Trigger::Main);
    let with = |want: bool| {
        trails
            .iter()
            .filter(move |t| main(t) == want)
            .filter_map(|t| t.abort.map(|b| (t.script, b)))
    };
    with(false).chain(with(true)).collect()
}

/// Calls each abort entry of `aborts` with `DE` the base `base`; `BC` and
/// `DE` are kept, A and HL die.
pub(crate) fn abort_calls(a: &mut Asm, aborts: &[(usize, ldh_ir::lir::BlockId)], base: u16) {
    a.op("push bc");
    a.op("push de");
    for &(script, b) in aborts {
        a.op(format!("ld de, {}", hex(base)));
        a.op(format!("call {}", crate::label(script, b)));
    }
    a.op("pop de");
    a.op("pop bc");
}

/// A scene change's abort of the old scene's live trails, their `finally`
/// bodies run (ldh-interp lifecycle.rs ▸ goto_now): the scene's, then
/// each live slot's in group and slot order. `C` is kept.
pub(crate) fn scene_aborts(a: &mut Asm, p: &Program, si: usize) {
    let s = &p.scenes[si];
    let own = trails_aborted(&s.trails);
    if !own.is_empty() {
        abort_calls(a, &own, s.record);
    }
    let mut groups = s.groups.clone();
    groups.sort_unstable();
    for g in groups {
        let group = &p.groups[g];
        let aborts = trails_aborted(&p.kinds[group.kind].trails);
        if aborts.is_empty() {
            continue;
        }
        for &slot in &group.slots {
            let skip = a.fresh();
            a.op(format!("ld a, [{}]", hex(slot)));
            a.op("and a");
            a.op(format!("jp z, {skip}"));
            abort_calls(a, &aborts, slot);
            a.label(skip);
        }
    }
}
