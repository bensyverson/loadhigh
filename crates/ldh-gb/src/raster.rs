//! Raster bands (raster.asm; 04 §7 ▸ Raster bands; 06 ▸ Interrupts ▸
//! STAT handler): `RASTER`, which runtime.asm reads, the handlers, each
//! scene's table of stretches and fill routine, and
//! [`ldh_ir::lir::Op::BandStore`].

use ldh_ir::lir::{Axis, Operand, Program, Source, Stretch};

use crate::EmitError;
use crate::asm::Asm;
use crate::code::load_byte;

/// raster.asm, embedded with the write queue's layer, whose frames it
/// shows.
pub(crate) const RASTER: &str = include_str!("raster.asm");

/// Whether some scene names a band.
pub(crate) fn any(p: &Program) -> bool {
    p.raster.is_some()
}

/// `RASTER`, and `RASTER_X` and `RASTER_Y` for the axes some band moves.
pub(crate) fn constants(a: &mut Asm, p: &Program) -> Result<(), EmitError> {
    let Some(r) = &p.raster else {
        return Ok(());
    };
    if p.queue.is_none() {
        return Err(EmitError::Lir(
            "raster bands with no write queue's layer to show their frames".into(),
        ));
    }
    if crate::hud::any(p) {
        return Err(EmitError::Lir(
            "raster bands and a window in one program share the STAT vector".into(),
        ));
    }
    a.op("DEF RASTER EQU 1");
    // The vector, before raster.asm, writes SCX; camera.rs names the
    // scroll registers in a program with a camera, and hud.asm, which a
    // program with bands does not embed, STAT's and LYC's.
    if p.camera.is_none() {
        a.op("DEF rSCY EQU $FF42");
        a.op("DEF rSCX EQU $FF43");
    }
    a.op("DEF rSTAT EQU $FF41");
    a.op("DEF rLYC EQU $FF45");
    if r.axes[0] {
        a.op("DEF RASTER_X EQU 1");
    }
    if r.axes[1] {
        a.op("DEF RASTER_Y EQU 1");
    }
    Ok(())
}

/// The handler a stretch's lines' HBlanks jump to, for a stretch by line.
fn handler(st: &Stretch) -> Option<&'static str> {
    match (st.x == Source::Lines, st.y == Source::Lines) {
        (true, true) => Some("RasterLineXY"),
        (true, false) => Some("RasterLineX"),
        (false, true) => Some("RasterLineY"),
        (false, false) => None,
    }
}

/// Loads one axis's first value into `reg` and its next line's into
/// `next` (raster.asm): the camera's scroll (0 without a camera), the
/// shown page's byte at the stretch's first line, or that and the next.
fn load(a: &mut Asm, p: &Program, st: &Stretch, axis: Axis) {
    let (src, reg, next, page, cam) = match axis {
        Axis::X => (st.x, "b", "hRasterNX", "hRasterPX", "hRasterCX"),
        Axis::Y => (st.y, "c", "hRasterNY", "hRasterPY", "hRasterCY"),
    };
    match src {
        Source::Camera => {
            if p.camera.is_some() {
                a.op(format!("ldh a, [{cam}]"));
            } else {
                a.op("xor a");
            }
            a.op(format!("ld {reg}, a"));
        }
        Source::Fixed | Source::Lines => {
            a.op(format!("ldh a, [{page}]"));
            a.op("ld h, a");
            a.op(format!("ld l, {}", st.first));
            if src == Source::Lines {
                a.op("ld a, [hl+]");
                a.op(format!("ld {reg}, a"));
                a.op("ld a, [hl]");
            } else {
                a.op("ld a, [hl]");
                a.op(format!("ld {reg}, a"));
            }
        }
    }
    a.op(format!("ldh [{next}], a"));
}

/// The label of scene `si`'s entry for stretch `j` (j ≥ 1), or its head.
fn entry(si: usize, j: usize) -> String {
    if j == 0 {
        format!("RasterHead{si}")
    } else {
        format!("RasterEntry{si}_{j}")
    }
}

/// Stretch `j` of scene `si`'s code: its values loaded, then (for an
/// entry) the wait for the line's HBlank, the two writes, and its lines'
/// state and the next entry armed.
fn stretch(a: &mut Asm, p: &Program, si: usize, stretches: &[Stretch], j: usize) {
    let st = &stretches[j];
    let head = j == 0;
    a.label(format!("{}:", entry(si, j)));
    if !head {
        a.op("push hl");
        a.op("push bc");
    }
    load(a, p, st, Axis::X);
    load(a, p, st, Axis::Y);
    if !head {
        a.label(".mode0");
        a.op("ldh a, [rSTAT]");
        a.op("and 3");
        a.op("jr nz, .mode0");
    }
    a.op("ld a, b");
    a.op("ldh [rSCX], a");
    a.op("ld a, c");
    a.op("ldh [rSCY], a");
    let next = stretches.get(j + 1);
    let after = next.map_or("RasterNone".to_owned(), |_| entry(si, j + 1));
    let (jump, lines) = match handler(st) {
        Some(h) => (h.to_owned(), true),
        None => (after.clone(), false),
    };
    a.op(format!("ld a, LOW({jump})"));
    a.op("ldh [hRasterJump + 1], a");
    a.op(format!("ld a, HIGH({jump})"));
    a.op("ldh [hRasterJump + 2], a");
    if lines {
        a.op(format!("ld a, {}", st.first + 2));
        a.op("ld [wRasterIdx], a");
        a.op(format!("ld a, {}", st.end));
        a.op("ld [wRasterIdx + 1], a");
        a.op(format!("ld a, LOW({after})"));
        a.op("ld [wRasterAfter], a");
        a.op(format!("ld a, HIGH({after})"));
        a.op("ld [wRasterAfter + 1], a");
    }
    a.op(format!(
        "ld a, {}",
        next.map_or("$FF".to_owned(), |n| (n.first - 1).to_string())
    ));
    a.op("ldh [rLYC], a");
    if lines {
        // In the entry's HBlank or the line after: no edge until the
        // next HBlank.
        a.op("ld a, STAT_HBLANK");
        a.op("ldh [rSTAT], a");
        a.op("ld hl, rIF");
        a.op("res 1, [hl]");
    }
    if head {
        a.op("ret");
    } else {
        a.op("pop bc");
        a.op("pop hl");
        a.op("pop af");
        a.op("reti");
    }
}

/// Each scene's head and entries, and its fill, after the handlers.
pub(crate) fn data(a: &mut Asm, p: &Program, file: &str) {
    let Some(r) = &p.raster else {
        return;
    };
    a.section(file, 1, "raster schedules", "ROM0");
    a.op(format!(
        "ASSERT {} <= 128, \"a raster table index past a byte\"",
        p.scenes.len()
    ));
    a.label("RasterHeads:");
    for si in 0..p.scenes.len() {
        a.op(format!("dw {}", entry(si, 0)));
    }
    a.label("RasterFills:");
    for si in 0..p.scenes.len() {
        match r.fills.get(si).copied().flatten() {
            Some(ri) => a.op(format!("dw {}", crate::banks::routine_target(a, p, ri))),
            None => a.op("dw RasterNoFill"),
        }
    }
    let whole = [Stretch {
        first: 0,
        end: 144,
        x: Source::Camera,
        y: Source::Camera,
    }];
    for si in 0..p.scenes.len() {
        let stretches = match r.scenes.get(si) {
            Some(s) if !s.is_empty() => s.as_slice(),
            _ => &whole,
        };
        for j in 0..stretches.len() {
            stretch(a, p, si, stretches, j);
        }
    }
}

/// Scene `si`'s fill runs, and its schedule is shown from the first frame
/// taken after (raster.asm ▸ RasterTake), with the pages that fill writes:
/// a VBlank before then, a lag frame after a seamless start, shows the
/// last scene's schedule over its pages (review rv187 F1).
pub(crate) fn scene_start(a: &mut Asm, p: &Program, si: usize) {
    if !any(p) {
        return;
    }
    a.op(format!("ld a, {si}"));
    a.op("ld [wRasterNext], a");
    a.op("xor a");
    a.op("ld [wBandFilled], a");
}

/// [`ldh_ir::lir::Op::BandStore`]: `src` at line `line` of the page not
/// shown. A, H and L die.
pub(crate) fn store(
    a: &mut Asm,
    axis: Axis,
    line: &Operand,
    src: &Operand,
) -> Result<(), EmitError> {
    let direct = |o: &Operand| {
        matches!(
            o,
            Operand::Tmp { .. } | Operand::Abs { .. } | Operand::Imm { .. }
        )
    };
    if !direct(line) || !direct(src) {
        return Err(EmitError::Lir(format!(
            "a BandStore of {src:?} at {line:?}"
        )));
    }
    load_byte(a, line, 0);
    a.op("ld l, a");
    a.op(match axis {
        Axis::X => "ldh a, [hRasterPX]",
        Axis::Y => "ldh a, [hRasterPY]",
    });
    a.op("xor 1");
    a.op("ld h, a");
    load_byte(a, src, 0);
    a.op("ld [hl], a");
    Ok(())
}
