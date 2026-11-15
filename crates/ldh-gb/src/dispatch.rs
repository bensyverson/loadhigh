//! K8: each scene's dispatch of each event, with its slot, freeze and idle
//! tests, and K8 raise (EMIT_RAISE, the `wait until` label test, the
//! position and pooled compares, and RAISE_MARK).

use ldh_ir::lir::{Entry, OwnerAt, Program, Raise, Shape};

use crate::EmitError;
use crate::asm::{Asm, hex};
use crate::code::{a1, resume_at};
use crate::walk::bits_test;

pub fn dispatches(a: &mut Asm, p: &Program, si: usize) -> Result<(), EmitError> {
    let s = &p.scenes[si];
    for e in 0..p.events.len() {
        a.label(crate::dispatch_label(si, e));
        let Some(d) = s.dispatches.iter().find(|d| d.event == e) else {
            a.op("ret");
            continue;
        };
        a.op("push de");
        for entry in &d.entries {
            self::entry(a, p, si, entry)?;
        }
        a.op("pop de");
        a.op("ret");
    }
    Ok(())
}

fn entry(a: &mut Asm, p: &Program, si: usize, entry: &Entry) -> Result<(), EmitError> {
    let s = &p.scenes[si];
    let skip = a.fresh();
    let trail = match entry.owner {
        OwnerAt::Scene => {
            a.op(format!("ld de, {}", hex(s.record)));
            &s.trails[entry.trail]
        }
        OwnerAt::Slot { kind, address } => {
            a.op(format!("ld de, {}", hex(address)));
            a.op("ld a, [de]");
            a.op("dec a");
            a.op("cp $3F");
            a.op(format!("jp nc, {skip}"));
            &p.kinds[kind].trails[entry.trail]
        }
    };
    if s.suspends {
        bits_test(a, p, &entry.freeze, &format!("jp nz, {skip}"));
    }
    if trail.shape != Shape::D {
        a1(a, resume_at(trail).unwrap_or(0));
        a.op("ld a, [hl]");
        a.op("and a");
        a.op(format!("jp nz, {skip}"));
    }
    let script = &p.scripts[entry.script];
    a.op(format!("call {}", crate::label(entry.script, script.entry)));
    if entry.raise != Raise::Never {
        let (Shape::T, Some(k)) = (trail.shape, trail.record) else {
            return Err(EmitError::Lir(format!(
                "{}: a raise of a record that is not T",
                script.name
            )));
        };
        position_compare(a, &entry.raise, &skip);
        let untils: Vec<String> = entry
            .until_blocks
            .iter()
            .map(|&b| crate::label(entry.script, b))
            .collect();
        raise(a, k, &untils, entry.mark, &skip);
    }
    a.label(skip);
    Ok(())
}

/// Errata 9's position compare, and the pooled base compare where the
/// emitter can be another slot of the entered kind: falls through to the
/// raise when the record is ahead, else jumps to `behind`.
fn position_compare(a: &mut Asm, raise: &Raise, behind: &str) {
    let Raise::Compare { place, kind_places } = raise else {
        return;
    };
    let Some((lo, hi)) = kind_places else {
        a.op("ld a, [wEmitPos]");
        a.op(format!("cp {place}"));
        a.op(format!("jp nc, {behind}"));
        return;
    };
    let (outside, ahead) = (a.fresh(), a.fresh());
    a.op("ld a, [wEmitPos]");
    a.op(format!("cp {lo}"));
    a.op(format!("jr c, {outside}"));
    a.op(format!("cp {}", u16::from(*hi) + 1));
    a.op(format!("jr nc, {outside}"));
    // In the kind: a slot of a higher base is ahead; the emitter's own
    // slot is ahead when its turn comes before the record's.
    a.op("ld a, [wEmitter + 1]");
    a.op("cp d");
    a.op(format!("jr c, {ahead}"));
    a.op(format!("jp nz, {behind}"));
    a.op("ld a, [wEmitter]");
    a.op("cp e");
    a.op(format!("jr c, {ahead}"));
    a.op(format!("jp nz, {behind}"));
    a.label(&outside);
    a.op("ld a, [wEmitPos]");
    a.op(format!("cp {place}"));
    a.op(format!("jp nc, {behind}"));
    a.label(ahead);
}

/// EMIT_RAISE (with the `wait until` label test) and, when `mark`,
/// RAISE_MARK, for the T record at `k` from `DE`.
fn raise(a: &mut Asm, k: u16, untils: &[String], mark: bool, done: &str) {
    a1(a, k + 2);
    a.op("ld a, [hl]");
    a.op("and a");
    a.op(format!("jp z, {done}"));
    for u in untils {
        let no = a.fresh();
        a.op("ld a, [hl]");
        a.op(format!("cp HIGH({u})"));
        a.op(format!("jr nz, {no}"));
        a.op("inc l");
        a.op("ld a, [hl]");
        a.op("dec l");
        a.op(format!("cp LOW({u})"));
        a.op(format!("jp z, {done}"));
        a.label(no);
    }
    let (nz, inc, mk) = (a.fresh(), a.fresh(), a.fresh());
    a.op("dec l");
    a.op("dec l");
    a.op("ld a, [hl+]");
    a.op("or [hl]");
    a.op(format!("jr nz, {nz}"));
    a.op("dec l");
    a.op("ld [hl], 1");
    a.op(format!("jr {inc}"));
    a.label(nz);
    a.op("dec l");
    a.label(inc);
    a.op("inc [hl]");
    a.op(format!("jr nz, {mk}"));
    a.op("inc l");
    a.op("inc [hl]");
    a.label(mk);
    if mark {
        a.op("ld hl, wRaisedH");
        a.op("ld a, [hl+]");
        a.op("ld c, a");
        a.op("ld b, [hl]");
        a.op("ld [hl], d");
        a.op("dec l");
        a.op("ld a, e");
        a.op(format!("add {}", k - 2));
        a.op("ld [hl], a");
        a.op("ld l, a");
        a.op("ld h, d");
        a.op("ld [hl], c");
        a.op("inc l");
        a.op("ld [hl], b");
    }
}
