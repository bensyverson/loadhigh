//! `race`'s rows (patterns.md T12, T13; Errata 24, 35): the fork stores
//! each later branch's resume, the winner nulls the losers' records, and a
//! later winner sends the walk back to the parent's turn for the join.

use ldh_ir::lir::{BlockId, Shape, Trail};

use crate::asm::Asm;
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
