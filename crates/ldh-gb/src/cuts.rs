//! A `cut` on the ROM (cut.asm; patterns.md Errata 82 to 87): `CUT`,
//! which runtime.asm reads, the between-ticks path, the issue's count and
//! the lift (cut_timers.rs), the scene start's reset, and
//! [`Term::WaitBetween`]'s arming, in a program whose LIR holds one. A
//! program with none emits none of it, so its bytes are what they were.

use ldh_ir::lir::{Program, SiteIx, Term};

use crate::EmitError;
use crate::asm::Asm;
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
    ldh_ir::lir::Kernel::Cut.linked(p)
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

/// The between-ticks path with each site's count and lift, and the fade
/// step, each where it is used.
pub(crate) fn layers(a: &mut Asm, p: &Program, file: &str) {
    // fade.asm first: cut.asm's held fade out reads its constants.
    if crate::fade::any(p) {
        crate::embed(a, crate::fade::FADE);
    }
    if any(p) {
        crate::embed(a, CUT);
        a.section(file, 1, "cut lifts", "ROM0");
        for site in sites(p) {
            crate::cut_timers::lift(a, p, site);
            if crate::cut_timers::counts_any(p, site) {
                crate::cut_timers::count(a, p, site);
            }
        }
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
    a.op("ld [wCutRec], a");
    a.op("ld a, h");
    a.op("ld [wCutRec + 1], a");
    a.op("ld a, e");
    a.op("ld [wCutBase], a");
    a.op("ld a, d");
    a.op("ld [wCutBase + 1], a");
    a.op(format!("ld a, {}", fade & 0xFF));
    a.op("ld [wCutN], a");
    a.op(format!("ld a, {}", fade >> 8));
    a.op("ld [wCutN + 1], a");
    a.op(format!("ld a, LOW(CutLift_{site})"));
    a.op("ld [wCutLiftAt], a");
    a.op(format!("ld a, HIGH(CutLift_{site})"));
    a.op("ld [wCutLiftAt + 1], a");
    a.op("ld a, 1");
    a.op("ldh [hCutPending], a");
    a.op("ld [wCutBody], a");
    a.op("ret");
    Ok(())
}

/// Before a cut's `Op::SuspendSet` at its issue: `CutCount_<site>`
/// (cut_timers.rs), where the site has a timer to count. `DE` is the
/// owner's base; A and HL die.
pub(crate) fn issue(a: &mut Asm, p: &Program, site: SiteIx) {
    if sites(p).contains(&site) && crate::cut_timers::counts_any(p, site) {
        a.op(format!("call CutCount_{site}"));
    }
}

/// A scene start, in a program with a cut: no fade-in freeze, held
/// fade-out or lift outlives it, and its palettes start as the identity
/// (cut.asm ▸ CutSceneStart).
pub(crate) fn scene_start(a: &mut Asm, p: &Program) {
    if any(p) {
        a.op("call CutSceneStart");
    }
}

/// [`Op::Fade`] out in a program with a cut: N to `wFadeNext`, and
/// `CutFadeOut` starts it, or holds it while a fade-in freeze is to come
/// (cut.asm). A and HL die.
pub(crate) fn fade_out(a: &mut Asm, n: u16) {
    a.op(format!("ld a, {}", n & 0xFF));
    a.op("ld [wFadeNext], a");
    a.op(format!("ld a, {}", n >> 8));
    a.op("ld [wFadeNext + 1], a");
    a.op("call CutFadeOut");
}
