//! Phase 6 (patterns.md Errata 14): what sprites.asm takes from the LIR's
//! [`Sprites`]: the root fields' offsets and the profile's figures as
//! constants, the sheets' tiles and object tables as ROM data, and each
//! scene's `P6_<scene>`, which walks its groups' slots, kinds in
//! declaration order and slots in index order (04 §7 ▸ Sprites), calling
//! `ObjActor` for each slot of a kind that draws.

use ldh_ir::lir::{Object, Program, Sheet, SpriteCycle, Sprites};
use ldh_tables::Scalar;

use crate::EmitError;
use crate::asm::{Asm, hex};

/// OAM DMA copies 160 bytes, 40 objects of 4.
const DMA_OBJECTS: u8 = 40;
/// The objects' tile block, `$8000-$87FF`: objects always read `$8000`-based
/// ids, whatever LCDC bit 4 gives the background.
const TILE_BLOCK: u32 = 0x8000;
const TILE_BYTES: u32 = 16;
/// OAM attribute bits: an object's X and Y flips.
const ATTR_FLIP_X: u8 = 0x20;
const ATTR_FLIP_Y: u8 = 0x40;
/// An object's width, and OAM's origin: 8 left of and 16 above the
/// screen's top left.
const OBJECT_WIDTH: u16 = 8;
const OAM_X: u16 = 8;
const OAM_Y: u16 = 16;

fn sheet_label(s: usize) -> String {
    format!("Sheet{s}")
}

/// The offset of the root field `name`, the same in every kind that
/// draws, of type `ty`.
fn root_offset(p: &Program, s: &Sprites, name: &str, ty: Scalar) -> Result<u16, EmitError> {
    let mut found = None;
    for (k, kind) in p.kinds.iter().enumerate() {
        if s.kinds.get(k).copied().flatten().is_none() {
            continue;
        }
        let f =
            kind.fields.iter().find(|f| f.name == name).ok_or_else(|| {
                EmitError::Lir(format!("kind {} draws and has no {name}", kind.name))
            })?;
        if f.ty != ty {
            return Err(EmitError::Lir(format!(
                "kind {}'s {name} is a {:?}",
                kind.name, f.ty
            )));
        }
        match found {
            None => found = Some(f.offset),
            Some(o) if o == f.offset => {}
            Some(o) => {
                return Err(EmitError::NoRow(format!(
                    "a root field {name} at offset {} in kind {} and {o} in another",
                    f.offset, kind.name
                )));
            }
        }
    }
    found.ok_or_else(|| EmitError::Lir("sprites that no kind draws".into()))
}

/// The constants sprites.asm reads, before the hardware layer.
pub fn constants(a: &mut Asm, p: &Program) -> Result<(), EmitError> {
    let Some(s) = &p.sprites else {
        return Ok(());
    };
    if p.queue.is_none() {
        return Err(EmitError::Lir(
            "sprites with no write queue to publish their frame".into(),
        ));
    }
    if p.memory.symbol("wOAM").is_none_or(|o| o.address % 256 != 0) {
        return Err(EmitError::Lir("sprites with no wOAM on a page".into()));
    }
    if s.objects != DMA_OBJECTS {
        return Err(EmitError::NoRow(format!(
            "a shadow OAM of {} objects (DMA copies {DMA_OBJECTS})",
            s.objects
        )));
    }
    if s.kinds.len() != p.kinds.len() {
        return Err(EmitError::Lir(
            "sprites' kinds are not the program's".into(),
        ));
    }
    let fields = [
        ("OBJ_POSX", "pos.x", Scalar::Px),
        ("OBJ_POSY", "pos.y", Scalar::Px),
        ("OBJ_FRAME", "frame", Scalar::U8),
        ("OBJ_FLIP", "flip", Scalar::Bool),
        ("OBJ_VISIBLE", "visible", Scalar::Bool),
    ];
    a.op("DEF SPRITES EQU 1");
    if a.bank.banked() {
        a.op("DEF SPRITE_TILES_BANKED EQU 1");
    }
    for (def, name, ty) in fields {
        let off = root_offset(p, s, name, ty)?;
        a.op(format!("DEF {def} EQU {off}"));
    }
    a.op(format!("DEF SCREEN_W EQU {}", s.screen_width));
    a.op(format!("DEF SCREEN_H EQU {}", s.screen_height));
    a.op(format!("DEF OAM_BYTES EQU {}", u16::from(s.objects) * 4));
    let vram = TILE_BLOCK + u32::from(s.first_tile) * TILE_BYTES;
    a.op(format!("DEF SPRITE_VRAM EQU {}", hex(vram as u16)));
    let (x, y) = reach(&s.sheets);
    a.op(format!("DEF OBJ_REACH_X EQU {x}"));
    a.op(format!("DEF OBJ_REACH_Y EQU {y}"));
    if cycles(p) {
        if p.memory.symbol("wCycle").is_none() {
            return Err(EmitError::Lir("a sprites cycle with no wCycle".into()));
        }
        a.op("DEF CYCLE EQU 1");
    }
    Ok(())
}

/// The largest X and Y byte any object holds before a position is added,
/// flipped frames included: how far past the screen an entry's sum can go.
fn reach(sheets: &[Sheet]) -> (u16, u16) {
    let objects = || {
        sheets
            .iter()
            .flat_map(|sheet| sheet.frames.iter().flatten().map(move |o| (sheet.width, o)))
    };
    let x = objects()
        .map(|(width, o)| o.dx.max(width.saturating_sub(OBJECT_WIDTH + o.dx)) + OAM_X)
        .max();
    let y = objects().map(|(_, o)| o.dy + OAM_Y).max();
    (x.unwrap_or(0), y.unwrap_or(0))
}

/// One frame's objects as OAM bytes, flipped for a flipped actor (the
/// columns mirrored and each object's X flip toggled, as the interpreter
/// draws one).
fn frame_bytes(sheet: &Sheet, objects: &[Object], flipped: bool) -> Result<Vec<u8>, EmitError> {
    let mut out = vec![(objects.len() * 4) as u8];
    for o in objects {
        let dx = if flipped {
            sheet
                .width
                .checked_sub(OBJECT_WIDTH + o.dx)
                .ok_or_else(|| {
                    EmitError::Lir(format!("sheet {}: an object past its frame", sheet.name))
                })?
        } else {
            o.dx
        };
        let byte = |v: u16, what: &str| {
            u8::try_from(v).map_err(|_| {
                EmitError::Lir(format!(
                    "sheet {}: an object's {what} past a byte",
                    sheet.name
                ))
            })
        };
        let mut attr = 0;
        if o.flip_x != flipped {
            attr |= ATTR_FLIP_X;
        }
        if o.flip_y {
            attr |= ATTR_FLIP_Y;
        }
        out.extend([
            byte(o.dy + OAM_Y, "dy")?,
            byte(dx + OAM_X, "dx")?,
            o.tile,
            attr,
        ]);
    }
    if objects.len() * 4 > 255 {
        return Err(EmitError::NoRow(format!(
            "a frame of {} objects (sheet {})",
            objects.len(),
            sheet.name
        )));
    }
    Ok(out)
}

fn bytes(a: &mut Asm, data: &[u8]) {
    for chunk in data.chunks(16) {
        let list: Vec<String> = chunk.iter().map(|b| format!("${b:02X}")).collect();
        a.op(format!("db {}", list.join(", ")));
    }
}

/// The sheets' tiles and object tables, in ROM.
pub fn data(a: &mut Asm, p: &Program, file: &str) -> Result<(), EmitError> {
    let Some(s) = &p.sprites else {
        return Ok(());
    };
    if a.bank.banked() {
        a.unit_section(
            (file, 1, "sprite tiles"),
            "ROMX",
            crate::banks::Unit::SpriteTiles,
        );
    } else {
        a.section(file, 1, "sprite tiles", "ROM0");
    }
    a.label("SpriteTiles");
    bytes(a, &s.tiles);
    a.label("SpriteTilesEnd");
    for (i, sheet) in s.sheets.iter().enumerate() {
        a.section(file, 1, &format!("sprite {}", sheet.name), "ROM0");
        let l = sheet_label(i);
        let size = |v: u16| {
            u8::try_from(v)
                .map_err(|_| EmitError::Lir(format!("sheet {}: a frame side of {v}", sheet.name)))
        };
        let frames = u8::try_from(sheet.frames.len())
            .map_err(|_| EmitError::Lir(format!("sheet {}: past 255 frames", sheet.name)))?;
        a.label(&l);
        a.op(format!(
            "db {}, {}, {frames}",
            size(sheet.width)?,
            size(sheet.height)?
        ));
        for side in ["F", "X"] {
            for f in 0..sheet.frames.len() {
                a.op(format!("dw {l}_{side}{f}"));
            }
        }
        for (side, flipped) in [("F", false), ("X", true)] {
            for (f, objects) in sheet.frames.iter().enumerate() {
                a.label(format!("{l}_{side}{f}"));
                bytes(a, &frame_bytes(sheet, objects, flipped)?);
            }
        }
    }
    Ok(())
}

/// Whether some scene has a `sprites cycle` the program draws.
pub fn cycles(p: &Program) -> bool {
    p.sprites.is_some() && p.scenes.iter().any(|s| s.cycle.is_some())
}

/// `Phase6`, the switch on the scene, and each scene's `P6_<scene>`.
pub fn phase6(a: &mut Asm, p: &Program, file: &str) {
    let Some(s) = &p.sprites else {
        return;
    };
    a.section(file, 1, "phase 6", "ROM0");
    a.label("Phase6");
    a.op("ld a, [wScene]");
    crate::lifecycle::scene_switch(a, p, "P6_");
    for (si, scene) in p.scenes.iter().enumerate() {
        if let Some(cycle) = &scene.cycle {
            cycled_phase6(a, p, s, si, cycle);
            continue;
        }
        a.label(format!("P6_{si}"));
        a.op("xor a");
        a.op("ldh [hOamPtr], a");
        let done = a.fresh();
        for &g in &scene.groups {
            let group = &p.groups[g];
            let Some(sheet) = s.kinds.get(group.kind).copied().flatten() else {
                continue;
            };
            for &slot in &group.slots {
                a.op(format!("ld hl, {}", hex(slot)));
                a.op(format!("ld de, {}", sheet_label(sheet)));
                a.op("call ObjActor");
                a.op(format!("jp c, {done}"));
            }
        }
        a.label(done);
        a.op("jp OamRest");
    }
}

/// A cycled scene's `P6_<scene>` (04 §7 ▸ Sprites): its kept kinds'
/// actors in slot order, then sprites.asm ▸ CycleOrder over its
/// `Cycle_<scene>` table; kept actors past the table empty it and leave
/// the state as it was, as the interpreter's (ldh-interp cycle.rs). The
/// table: db Q, D; then per ordinal dw its slot's base and its kind's
/// sheet, both 0 for a kind whose sheet has no art.
fn cycled_phase6(a: &mut Asm, p: &Program, s: &Sprites, si: usize, cycle: &SpriteCycle) {
    a.label(format!("P6_{si}"));
    a.op("xor a");
    a.op("ldh [hOamPtr], a");
    let empty = a.fresh();
    for &g in &cycle.kept {
        let group = &p.groups[g];
        let Some(sheet) = s.kinds.get(group.kind).copied().flatten() else {
            continue;
        };
        for &slot in &group.slots {
            a.op(format!("ld hl, {}", hex(slot)));
            a.op(format!("ld de, {}", sheet_label(sheet)));
            a.op("call ObjActor");
            a.op(format!("jp c, {empty}"));
        }
    }
    if cycle.ordinals > 0 {
        a.op(format!("ld hl, Cycle_{si}"));
        a.op("call CycleOrder");
    }
    a.op("jp OamRest");
    a.label(&empty);
    a.op("xor a");
    a.op("ldh [hOamPtr], a");
    a.op("jp OamRest");
    a.label(format!("Cycle_{si}"));
    a.op(format!("db {}, {}", cycle.ordinals, cycle.step));
    for &(g, _) in &cycle.cycled {
        let group = &p.groups[g];
        let sheet = s.kinds.get(group.kind).copied().flatten();
        for &slot in &group.slots {
            match sheet {
                Some(sh) => a.op(format!("dw {}, {}", hex(slot), sheet_label(sh))),
                None => a.op("dw 0, 0"),
            }
        }
    }
}
