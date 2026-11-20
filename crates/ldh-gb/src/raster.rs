//! Raster bands (raster.asm; 04 §7 ▸ Raster bands; 06 ▸ Interrupts ▸
//! STAT handler): `RASTER`, which runtime.asm reads, the handlers, each
//! scene's schedule (its stretches merged with its window's splits,
//! rulings ▸ Hundred-nineteenth round 1) and fill routine, and
//! [`ldh_ir::lir::Op::BandStore`].

use ldh_ir::lir::{Axis, Operand, Program, Scene, Source, Stretch};

use crate::EmitError;
use crate::asm::Asm;
use crate::code::load_byte;
use crate::hud::Split;

/// raster.asm, embedded with the write queue's layer, whose frames it
/// shows.
pub(crate) const RASTER: &str = include_str!("raster.asm");

/// raster_stage.asm, the staged head's layout and the macro that applies
/// it, embedded ahead of runtime.asm.
pub(crate) const STAGE: &str = include_str!("raster_stage.asm");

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
    a.op("DEF RASTER EQU 1");
    // The vector, before raster.asm, writes SCX; camera.rs names the
    // scroll registers in a program with a camera, and hud.asm, in a
    // program with a window, STAT's and LYC's.
    if p.camera.is_none() {
        a.op("DEF rSCY EQU $FF42");
        a.op("DEF rSCX EQU $FF43");
    }
    if !crate::hud::any(p) {
        a.op("DEF rSTAT EQU $FF41");
        a.op("DEF rLYC EQU $FF45");
    }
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

/// One stretch of a scene's merged schedule (rulings ▸ Hundred-nineteenth
/// round 1): the stretch, the line of the shown page each axis of one
/// value reads it at, and the HUD split its entry also makes.
#[derive(Clone, Debug)]
struct Piece {
    st: Stretch,
    /// X's line and Y's, for an axis of one value.
    from: [u8; 2],
    split: Option<Split>,
}

/// The screen's lines (dmg).
const LINES: u8 = 144;

/// Scene `s`'s stretches merged with its window's splits: each split at
/// line L (written in L's HBlank, for line L + 1) becomes an entry at L,
/// so the stretch holding line L + 1 is cut there. A cut piece of a
/// stretch by line keeps its axis by line when two lines or more are
/// left, else becomes one value read at its line (the fill wrote every
/// line); an axis of one value keeps reading the line its stretch began
/// at, the only one the fill wrote. A split at line 143 (a top HUD of 18
/// rows) gets an entry of its own, past the last stretch.
fn merged(s: &Scene, stretches: &[Stretch]) -> Vec<Piece> {
    let mut out: Vec<Piece> = stretches
        .iter()
        .map(|st| Piece {
            st: *st,
            from: [st.first; 2],
            split: None,
        })
        .collect();
    if s.window_rows == 0 {
        return out;
    }
    for split in crate::hud::splits(s).1 {
        let cut = split.line + 1;
        if cut >= LINES {
            out.push(Piece {
                st: Stretch {
                    first: LINES,
                    end: LINES,
                    x: Source::Camera,
                    y: Source::Camera,
                },
                from: [LINES; 2],
                split: Some(split),
            });
            continue;
        }
        let Some(i) = out.iter().position(|x| x.st.first <= cut && cut < x.st.end) else {
            continue;
        };
        if out[i].st.first == cut {
            out[i].split = Some(split);
            continue;
        }
        let old = out[i].clone();
        let side = |first: u8, end: u8, src: Source, from: u8| match src {
            Source::Lines if end - first < 2 => (Source::Fixed, first),
            Source::Lines => (Source::Lines, first),
            other => (other, from),
        };
        let piece = |first: u8, end: u8, split: Option<Split>| {
            let (x, fx) = side(first, end, old.st.x, old.from[0]);
            let (y, fy) = side(first, end, old.st.y, old.from[1]);
            Piece {
                st: Stretch { first, end, x, y },
                from: [fx, fy],
                split,
            }
        };
        out[i] = piece(old.st.first, cut, old.split);
        out.insert(i + 1, piece(cut, old.st.end, Some(split)));
    }
    out
}

/// Loads one axis's first value into `reg` and its next line's into
/// `next` (raster.asm): the camera's scroll (0 without a camera), the
/// shown page's byte at the piece's line, or that and the next.
fn load(a: &mut Asm, p: &Program, pc: &Piece, axis: Axis) {
    let st = &pc.st;
    let (src, reg, next, page, cam, from) = match axis {
        Axis::X => (
            st.x,
            "b",
            "hRasterNX",
            "hRasterPX",
            "wRasterCam",
            pc.from[0],
        ),
        Axis::Y => (
            st.y,
            "c",
            "hRasterNY",
            "hRasterPY",
            "wRasterCam + 1",
            pc.from[1],
        ),
    };
    match src {
        Source::Camera => {
            if p.camera.is_some() {
                a.op(format!("ld a, [{cam}]"));
            } else {
                a.op("xor a");
            }
            a.op(format!("ld {reg}, a"));
        }
        Source::Fixed | Source::Lines => {
            a.op(format!("ldh a, [{page}]"));
            a.op("ld h, a");
            a.op(format!("ld l, {from}"));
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

/// The label of scene `si`'s entry for stretch `j` (j ≥ 1).
fn entry(si: usize, j: usize) -> String {
    format!("RasterEntry{si}_{j}")
}

/// What arms piece `j`'s lines and the entry after it: the handler the
/// next STAT interrupt runs, whether the piece is by line (its HBlank
/// source on), the entry after its lines, and the next entry's line
/// (None: no entry follows, LYC past the screen).
fn arming(si: usize, pieces: &[Piece], j: usize) -> (String, bool, String, Option<u8>) {
    let st = &pieces[j].st;
    let next = pieces.get(j + 1);
    let after = next.map_or("RasterNone".to_owned(), |_| entry(si, j + 1));
    let (jump, lines) = match handler(st) {
        Some(h) => (h.to_owned(), true),
        None => (after.clone(), false),
    };
    (jump, lines, after, next.map(|n| n.st.first - 1))
}

/// The stores in entry `j` (j ≥ 1) that run its piece's lines and arm the
/// entry after it: the handler, the lines' index, end and successor, the
/// next entry's line, and for a piece by line the HBlank source. The
/// head's are staged instead ([`head`]).
fn arm(a: &mut Asm, si: usize, pieces: &[Piece], j: usize) {
    let st = &pieces[j].st;
    let (jump, lines, after, lyc) = arming(si, pieces, j);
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
        lyc.map_or("$FF".to_owned(), |l| l.to_string())
    ));
    a.op("ldh [rLYC], a");
    if let (Some(lyc), false) = (lyc, lines) {
        // An entry whose HBlank ran short (a long line, or a split's
        // LCDC write) may write LYC after its line began, one line after
        // its own for a stretch of one line, and no request follows:
        // raised here, the next entry runs on this one's return and
        // waits for the line's HBlank (review rv192 F4). A request the
        // line's start raised is the same bit.
        a.op("ldh a, [rLY]");
        a.op(format!("cp {lyc}"));
        a.op("jr nz, .armed");
        a.op("ld hl, rIF");
        a.op("set 1, [hl]");
        a.label(".armed");
    }
    if lines {
        // In the entry's HBlank or the line after: no edge until the
        // next HBlank.
        a.op("ld a, STAT_HBLANK");
        a.op("ldh [rSTAT], a");
        a.op("ld hl, rIF");
        a.op("res 1, [hl]");
        // An entry an earlier stretch delayed may arm in the HBlank of
        // its stretch's first line, whose request the clear just took:
        // raised again, as RasterLast does, and run on the entry's
        // return.
        a.op("ldh a, [rLY]");
        a.op(format!("cp {}", st.first));
        a.op("jr nz, .armed");
        a.op("ldh a, [rSTAT]");
        a.op("and 3");
        a.op("jr nz, .armed");
        a.op("set 1, [hl]");
        a.label(".armed");
    }
}

/// Stores A in the staged head's field `field` (raster_stage.asm).
fn stage(a: &mut Asm, field: &str) {
    a.op(format!("ld [wRasterStage + {field}], a"));
}

/// Scene `si`'s head, `RasterStage<si>`, which main code runs as the
/// frame is published (queue.asm ▸ Publish, after raster.asm ▸
/// RasterStage staged the pages and the camera; D = the swap bit): all of
/// its line-0 stretch the take applies (raster_stage.asm ▸ RASTER_APPLY;
/// 06 ▸ VBlank handler), staged in `wRasterStage`. Line 0's scroll and
/// line 1's values come from the page the take will show (the shown one,
/// or the other when a fill set `wBandSwap`) and the camera's latched
/// scroll; the arming is the scene's constants. So the VBlank writes two
/// bytes before the drain and copies the rest after it, not a lookup, a
/// load and a schedule. Registers: A, H and L die.
fn head(a: &mut Asm, p: &Program, si: usize, pieces: &[Piece]) {
    let pc = &pieces[0];
    a.label(format!("RasterStage{si}:"));
    for (src, from, page, cam, l0, next) in [
        (
            pc.st.x,
            pc.from[0],
            "hRasterPX",
            "hCamScx",
            "RS_L0",
            "RS_NX",
        ),
        (
            pc.st.y,
            pc.from[1],
            "hRasterPY",
            "hCamScy",
            "RS_L0 + 1",
            "RS_NY",
        ),
    ] {
        match src {
            Source::Camera => {
                if p.camera.is_some() {
                    a.op(format!("ldh a, [{cam}]"));
                } else {
                    a.op("xor a");
                }
                stage(a, l0);
                stage(a, next);
            }
            Source::Fixed | Source::Lines => {
                a.op(format!("ldh a, [{page}]"));
                a.op("xor d");
                a.op("ld h, a");
                a.op(format!("ld l, {from}"));
                if src == Source::Lines {
                    a.op("ld a, [hl+]");
                    stage(a, l0);
                    a.op("ld a, [hl]");
                } else {
                    a.op("ld a, [hl]");
                    stage(a, l0);
                }
                stage(a, next);
            }
        }
    }
    let (jump, lines, after, lyc) = arming(si, pieces, 0);
    a.op(format!("ld a, LOW({jump})"));
    stage(a, "RS_JUMP");
    a.op(format!("ld a, HIGH({jump})"));
    stage(a, "RS_JUMP + 1");
    if lines {
        // The lines' index from line 2: line 1's values are staged.
        a.op(format!("ld a, {}", pc.st.first + 2));
        stage(a, "RS_IDX");
        a.op(format!("ld a, {}", pc.st.end));
        stage(a, "RS_IDX + 1");
        a.op(format!("ld a, LOW({after})"));
        stage(a, "RS_AFTER");
        a.op(format!("ld a, HIGH({after})"));
        stage(a, "RS_AFTER + 1");
    }
    a.op(format!(
        "ld a, {}",
        lyc.map_or("$FF".to_owned(), |l| l.to_string())
    ));
    stage(a, "RS_LYC");
    // A stretch of fixed values keeps the LYC source; one by line turns
    // on the HBlank source, whose first edge is line 0's HBlank.
    a.op(if lines {
        "ld a, STAT_HBLANK"
    } else {
        "ld a, STAT_LYC"
    });
    stage(a, "RS_STAT");
    a.op("ret");
}

/// Piece `j`'s entry (j ≥ 1): its values loaded, the wait for the line's
/// HBlank, its split's writes ahead of the scroll's (the window first, so
/// it lands on its line however short the HBlank), and its lines and the
/// next entry armed.
fn stretch(a: &mut Asm, p: &Program, si: usize, pieces: &[Piece], j: usize) {
    let pc = &pieces[j];
    a.label(format!("{}:", entry(si, j)));
    a.op("push hl");
    a.op("push bc");
    load(a, p, pc, Axis::X);
    load(a, p, pc, Axis::Y);
    a.label(".mode0");
    a.op("ldh a, [rSTAT]");
    a.op("and 3");
    a.op("jr nz, .mode0");
    if let Some(split) = pc.split {
        a.op(format!("ld a, {}", split.wx));
        a.op("ldh [rWX], a");
    }
    a.op("ld a, b");
    a.op("ldh [rSCX], a");
    a.op("ld a, c");
    a.op("ldh [rSCY], a");
    if pc.split.is_some_and(|x| x.obj) {
        // `rLCDC | OBJ` read, as hud.asm ▸ HudSplit does, but after the
        // wait and the scroll: before it, its 6 M made an entry that a
        // short stretch by line had delayed miss its HBlank.
        a.op("ldh a, [rLCDC]");
        a.op("or LCDC_SHOWN & LCDC_OBJ");
        a.op("ldh [rLCDC], a");
    }
    arm(a, si, pieces, j);
    a.op("pop bc");
    a.op("pop hl");
    a.op("pop af");
    a.op("reti");
}

/// Each scene's head, arming and entries, and its fill, after the
/// handlers.
pub(crate) fn data(a: &mut Asm, p: &Program, file: &str) {
    let Some(r) = &p.raster else {
        return;
    };
    a.section(file, 1, "raster schedules", "ROM0");
    a.op(format!(
        "ASSERT {} <= 128, \"a raster table index past a byte\"",
        p.scenes.len()
    ));
    a.label("RasterStages:");
    for si in 0..p.scenes.len() {
        a.op(format!("dw RasterStage{si}"));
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
        end: LINES,
        x: Source::Camera,
        y: Source::Camera,
    }];
    for (si, s) in p.scenes.iter().enumerate() {
        let stretches = match r.scenes.get(si) {
            Some(x) if !x.is_empty() => x.as_slice(),
            _ => &whole,
        };
        let pieces = merged(s, stretches);
        head(a, p, si, &pieces);
        for j in 1..pieces.len() {
            stretch(a, p, si, &pieces, j);
        }
    }
}

/// Scene `si`'s fill runs, and its schedule is shown from the first frame
/// taken after (raster.asm ▸ RasterStage), with the pages that fill writes:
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
