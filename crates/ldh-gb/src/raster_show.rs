//! The `show` target on the cartridge (04 §7 ▸ The `show` target; 05
//! Revision 1790): a line blank is LCDC with its background-and-window bit
//! and its object bit cleared (Pan Docs ▸ LCDC; on the DMG a disabled
//! background draws index 0 through BGP), a line shown is the scene's LCDC.
//!
//! The band's page holds the LCDC byte of each line, which the fill makes
//! ([`store`], from the band's `bool`): the scene's shown LCDC for the
//! line (hud.rs ▸ shown_lcdc, objects on from the line below a top HUD's
//! rows) with bits 0 and 1 cleared for a false. The writers copy bytes,
//! so a line's write is the two instructions a scroll's is. A scene with a
//! `show` band writes LCDC whole, never read-modify-write: a blank line
//! leaves bit 0 clear for the next piece to set.
//!
//! The write goes where the scroll's does, in the HBlank (or the next
//! line's object scan) before the line it is for: an entry loads the
//! piece's byte into H before it waits for the HBlank; a piece by line has
//! its own handler, which writes the byte the last line left in
//! `hRasterNS`.

use ldh_ir::lir::{Operand, Program, SHOW_ALL_SHOWN_AT, Source};

use crate::EmitError;
use crate::asm::Asm;
use crate::code::load_byte;
use crate::hud;
use crate::raster::stage;
use crate::raster_pieces::{LINES, Piece, Sched};

/// The shown LCDC of the piece's first line.
fn shown(sc: &Sched<'_>, pc: &Piece) -> &'static str {
    hud::shown_lcdc(sc.scene, pc.st.first)
}

/// Loads the byte at line `at` of the shown `show` page into A. H and L
/// die; `d` is the swap bit in a head (`xor d`), none in an entry.
fn page_byte(a: &mut Asm, at: u8, swapped: bool) {
    a.op("ldh a, [hRasterPS]");
    if swapped {
        a.op("xor d");
    }
    a.op("ld h, a");
    a.op(format!("ld l, {at}"));
    a.op("ld a, [hl]");
}

/// The top of a show scene's head: when the page it will show says every
/// line is shown, the idle head stages instead (`RasterStageIdle`, which
/// raster.rs places after the head). `d` is the swap bit. A, H and L die.
pub(crate) fn pick_idle(a: &mut Asm, si: usize) {
    page_byte(a, SHOW_ALL_SHOWN_AT, true);
    a.op("and a");
    a.op(format!("jp nz, RasterStageIdle{si}"));
}

/// A head's staging of the show fields (raster.rs ▸ head): line 0's LCDC
/// and, for a piece by line, line 1's. A, H and L die.
pub(crate) fn stage_head(a: &mut Asm, sc: &Sched<'_>, pc: &Piece) {
    match pc.st.show {
        Source::Camera => {
            a.op(format!("ld a, {}", shown(sc, pc)));
            stage(a, "RS_L0S");
        }
        Source::Fixed => {
            page_byte(a, pc.from[2], true);
            stage(a, "RS_L0S");
        }
        Source::Lines => {
            page_byte(a, pc.from[2], true);
            stage(a, "RS_L0S");
            a.op("inc l");
            a.op("ld a, [hl]");
            stage(a, "RS_NS");
        }
    }
}

/// An entry's loads before its wait: the piece's LCDC byte in H, for a
/// piece whose show source is not the camera's. A, H and L die.
pub(crate) fn load_entry(a: &mut Asm, pc: &Piece) {
    if pc.st.show != Source::Camera {
        page_byte(a, pc.from[2], false);
        a.op("ld h, a");
    }
}

/// An entry's LCDC write, after its scroll's: the piece's byte (in H) or
/// its shown one. In a scene without a `show` band the entry leaves LCDC
/// to its split, as before. A dies.
pub(crate) fn write_entry(a: &mut Asm, sc: &Sched<'_>, pc: &Piece) {
    if !sc.show {
        return;
    }
    if pc.st.show == Source::Camera {
        a.op(format!("ld a, {}", shown(sc, pc)));
    } else {
        a.op("ld a, h");
    }
    a.op("ldh [rLCDC], a");
}

/// A piece by line's entry, after its write: line first + 1's byte in
/// `hRasterNS`, which the first line's handler writes. A, H and L die.
pub(crate) fn tail_entry(a: &mut Asm, pc: &Piece) {
    if pc.st.show == Source::Lines {
        page_byte(a, pc.from[2] + 1, false);
        a.op("ldh [hRasterNS], a");
    }
}

/// The handler of piece `j` of scene `si` when its show source is by
/// line (raster_pieces.rs ▸ handler): the vector has written SCX; this
/// writes the line's LCDC, then SCY if that is by line too, and loads the
/// next line's values (raster.asm ▸ RasterLineXY's shape). The LCDC write
/// comes first, as it is the one a blank line is seen without.
pub(crate) fn handler(a: &mut Asm, sc: &Sched<'_>, si: usize, j: usize) {
    let st = &sc.pieces[j].st;
    a.label(format!("RasterLineS{si}_{j}:"));
    a.op("ldh a, [hRasterNS]");
    a.op("ldh [rLCDC], a");
    if st.y == Source::Lines {
        a.op("ldh a, [hRasterNY]");
        a.op("ldh [rSCY], a");
    }
    a.op("push hl");
    a.op("ld hl, wRasterIdx");
    a.op("ld a, [hl+]");
    a.op("cp [hl]");
    a.op("jp z, RasterLast");
    a.op("ld l, a");
    if st.x == Source::Lines {
        a.op("ldh a, [hRasterPX]");
        a.op("ld h, a");
        a.op("ld a, [hl]");
        a.op("ldh [hRasterNX], a");
    }
    if st.y == Source::Lines {
        a.op("ldh a, [hRasterPY]");
        a.op("ld h, a");
        a.op("ld a, [hl]");
        a.op("ldh [hRasterNY], a");
    }
    a.op("ldh a, [hRasterPS]");
    a.op("ld h, a");
    a.op("ld a, [hl+]");
    a.op("ldh [hRasterNS], a");
    a.op("ld a, l");
    a.op("ld [wRasterIdx], a");
    a.op("pop hl");
    a.op("pop af");
    a.op("reti");
}

/// [`ldh_ir::lir::Axis::Show`]'s store: the LCDC byte of line `line` of
/// scene `scene` into the page not shown, from `src`, a bool. The byte is
/// the scene's shown LCDC with its low two bits kept for a true and
/// cleared for a false; where a top HUD turns objects on at line 8N, the
/// two bits kept are those of the side of line 8N the line is on, chosen
/// without a branch (`cp` and `sbc a` make a mask). A, H and L die; BC is
/// kept.
pub(crate) fn store(
    a: &mut Asm,
    p: &Program,
    scene: u16,
    line: &Operand,
    src: &Operand,
) -> Result<(), EmitError> {
    let s = p
        .scenes
        .get(usize::from(scene))
        .ok_or_else(|| EmitError::Lir(format!("a show store for scene {scene}")))?;
    let (low, high) = (hud::shown_lcdc(s, 0), hud::shown_lcdc(s, LINES - 1));
    let top = u16::from(s.hud_rows) * 8;
    load_byte(a, line, 0);
    let split = low != high && top < u16::from(LINES);
    if split {
        a.op("push bc");
        // B = the kept bits: the low side's below line 8N, else the high's.
        a.op("ld c, a");
        a.op(format!("cp {top}"));
        a.op("sbc a");
        a.op(format!("and 3 & ({low}) ^ 3 & ({high})"));
        a.op(format!("xor 3 & ({high})"));
        a.op("ld b, a");
        a.op("ld a, c");
    }
    a.op("ld l, a");
    a.op("ldh a, [hRasterPS]");
    a.op("xor 1");
    a.op("ld h, a");
    load_byte(a, src, 0);
    a.op("dec a");
    a.op("cpl");
    if split {
        a.op("and b");
        a.op("pop bc");
    } else {
        a.op(format!("and 3 & ({high})"));
    }
    a.op(format!("or $FC & ({high})"));
    a.op("ld [hl], a");
    Ok(())
}
