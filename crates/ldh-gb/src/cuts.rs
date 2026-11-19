//! A `cut` on the ROM (cut.asm; patterns.md Errata 82 to 84): `CUT`,
//! which runtime.asm reads, the between-ticks path and the lift, and
//! [`Term::WaitBetween`]'s arming, in a program whose LIR holds one. A
//! program with none emits none of it, so its bytes are what they were.

use ldh_ir::lir::{Program, Shape, SiteIx, Term, Trail, Trigger};

use crate::EmitError;
use crate::asm::{Asm, hex};
use crate::code::ScriptCx;

/// The between-ticks path's assembly.
pub(crate) const CUT: &str = include_str!("cut.asm");

/// Every cut site, in script order.
fn sites(p: &Program) -> Vec<SiteIx> {
    p.scripts
        .iter()
        .flat_map(|s| &s.blocks)
        .filter_map(|b| match b.term {
            Term::WaitBetween { site, .. } => Some(site),
            _ => None,
        })
        .collect()
}

/// Whether any script arms a cut.
pub(crate) fn any(p: &Program) -> bool {
    !sites(p).is_empty()
}

/// `CUT` and `FADE` (fade.rs), before the hardware layer. The arming's
/// `hCutPending` and the between-ticks path are the write queue's.
pub(crate) fn constants(a: &mut Asm, p: &Program) -> Result<(), EmitError> {
    crate::fade::constants(a, p);
    if any(p) {
        if p.queue.is_none() {
            return Err(EmitError::Lir("a `cut` with no write queue".into()));
        }
        a.op("DEF CUT EQU 1");
    }
    Ok(())
}

/// The between-ticks path with each site's lift, and the fade step, each
/// where it is used.
pub(crate) fn layers(a: &mut Asm, p: &Program, file: &str) {
    if any(p) {
        crate::embed(a, CUT);
        lifts(a, p, file);
    }
    if crate::fade::any(p) {
        crate::embed(a, crate::fade::FADE);
    }
}

/// [`Term::WaitBetween`]: the record resumes at the body, and the cut is
/// armed for the VBlank after this tick (cut.asm). `DE` is the owner's
/// base.
pub(crate) fn arm(
    a: &mut Asm,
    cx: &ScriptCx<'_>,
    site: SiteIx,
    fade: u16,
    resume: &str,
) -> Result<(), EmitError> {
    crate::code::store_resume(a, cx, resume)?;
    a.op("dec l");
    a.op("ld a, l");
    a.op("ldh [hCutRec], a");
    a.op("ld a, h");
    a.op("ldh [hCutRec + 1], a");
    a.op("ld a, e");
    a.op("ldh [hCutBase], a");
    a.op("ld a, d");
    a.op("ldh [hCutBase + 1], a");
    a.op(format!("ld a, {}", fade & 0xFF));
    a.op("ldh [hCutN], a");
    a.op(format!("ld a, {}", fade >> 8));
    a.op("ldh [hCutN + 1], a");
    a.op(format!("ld a, LOW(CutLift_{site})"));
    a.op("ldh [hCutLiftAt], a");
    a.op(format!("ld a, HIGH(CutLift_{site})"));
    a.op("ldh [hCutLiftAt + 1], a");
    a.op("ld a, 1");
    a.op("ldh [hCutPending], a");
    a.op("ldh [hCutBody], a");
    a.op("ret");
    Ok(())
}

/// Each cut site's lift, `CutLift_<site>`, which cut.asm ▸ CutTick jumps
/// to at the start of phase 3 of the tick its trail resumes in: the
/// site's bit cleared, and, since ldh-interp counts `every N` down in
/// phase 2, before the lift (scheduler.rs ▸ logic), every `every N`
/// timer of the current scene the site froze that is not at 0 takes 1
/// more, which its turn in this tick's walk takes back (Errata 83). `HL`
/// and `A` die.
fn lifts(a: &mut Asm, p: &Program, file: &str) {
    let sites = sites(p);
    if sites.is_empty() {
        return;
    }
    a.section(file, 1, "cut lifts", "ROM0");
    for site in sites {
        a.label(format!("CutLift_{site}"));
        for (byte, mask) in crate::walk::site_bytes(p, &[site]) {
            a.op(format!("ld hl, wSuspend + {byte}"));
            a.op(format!("res {}, [hl]", mask.trailing_zeros()));
        }
        let frozen = |t: &Trail| {
            matches!(t.trigger, Trigger::Every(_))
                && t.shape == Shape::T
                && t.frozen_by.contains(&site)
        };
        for (si, scene) in p.scenes.iter().enumerate() {
            let records: Vec<u16> = scene
                .trails
                .iter()
                .filter(|t| frozen(t))
                .filter_map(|t| t.record.map(|r| scene.record + r))
                .collect();
            let mut slotted: Vec<(u16, u16)> = Vec::new();
            for &g in &scene.groups {
                let group = &p.groups[g];
                for t in p.kinds[group.kind].trails.iter().filter(|t| frozen(t)) {
                    if let Some(r) = t.record {
                        slotted.extend(group.slots.iter().map(|&slot| (slot, r)));
                    }
                }
            }
            if records.is_empty() && slotted.is_empty() {
                continue;
            }
            let other = a.fresh();
            a.op("ld a, [wScene]");
            a.op(format!("cp {si}"));
            a.op(format!("jr nz, {other}"));
            for r in records {
                more(a, r);
            }
            for (slot, r) in slotted {
                let dead = a.fresh();
                a.op(format!("ld a, [{}]", hex(slot)));
                a.op("dec a");
                a.op("cp $3F");
                a.op(format!("jr nc, {dead}"));
                more(a, slot + r);
                a.label(dead);
            }
            a.label(other);
        }
        a.op("and a"); // carry clear: CutTick's caller runs the tick
        a.op("ret");
    }
}

/// The 16-bit timer at `at` takes 1 more unless it is 0.
fn more(a: &mut Asm, at: u16) {
    let done = a.fresh();
    a.op(format!("ld hl, {}", hex(at)));
    a.op("ld a, [hl+]");
    a.op("or [hl]");
    a.op(format!("jr z, {done}"));
    a.op("dec l");
    a.op("inc [hl]");
    a.op(format!("jr nz, {done}"));
    a.op("inc l");
    a.op("inc [hl]");
    a.label(done);
}
