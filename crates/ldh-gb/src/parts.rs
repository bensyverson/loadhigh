//! Sprite parts on the ROM (04 §7 ▸ Sprite parts; patterns.md Errata 175
//! to 178): parts.asm's routines, embedded in a program with a parted
//! sprite whose composed art the build holds, each sprite's descriptor and
//! tables in ROM0, and its store (the units and the slot index) in ROMX,
//! mapped around each read in a banked program. A part's assignment and
//! `pending` call the routines; a parted sprite the build has no art for
//! keeps only its look's bytes.

use ldh_ir::lir::{Operand, Program, SpriteParts};

use crate::EmitError;
use crate::asm::Asm;
use crate::code::{load_byte, store_byte};

/// The parts routines' assembly.
pub(crate) const PARTS: &str = include_str!("parts.asm");

/// The descriptor's byte offsets, parts.asm's PD_.
const PD: [(&str, u8); 11] = [
    ("PD_PARTS", 0),
    ("PD_SLOTS", 1),
    ("PD_TILE", 2),
    ("PD_WIDE", 3),
    ("PD_WORD", 4),
    ("PD_BANK", 6),
    ("PD_INDEX", 7),
    ("PD_UNITS", 9),
    ("PD_VARIANTS", 11),
    ("PD_TILES", 13),
    ("PD_HELD", 15),
];

fn parted(p: &Program) -> &[SpriteParts] {
    p.sprites.as_ref().map_or(&[], |s| s.parts.as_slice())
}

/// Whether the program streams a parted sprite's slots.
pub(crate) fn any(p: &Program) -> bool {
    !parted(p).is_empty()
}

/// The descriptor index of parted sprite `sprite`, where the build holds
/// its art.
fn desc_of(p: &Program, sprite: u8) -> Option<usize> {
    parted(p).iter().position(|s| s.sprite == sprite)
}

/// The constants parts.asm reads, before the hardware layer.
pub(crate) fn constants(a: &mut Asm, p: &Program) -> Result<(), EmitError> {
    if !any(p) {
        return Ok(());
    }
    if p.queue.is_none() {
        return Err(EmitError::Lir("sprite parts with no write queue".into()));
    }
    let n = u8::try_from(parted(p).len())
        .map_err(|_| EmitError::Lir("more than 255 parted sprites".into()))?;
    a.op("DEF PARTS EQU 1");
    a.op(format!("DEF PARTS_N EQU {n}"));
    a.op(format!("DEF PART_UNIT EQU {}", ldh_ir::lir::UNIT_BYTES));
    if a.bank.banked() {
        a.op("DEF PARTS_BANKED EQU 1");
    }
    for (name, off) in PD {
        a.op(format!("DEF {name} EQU {off}"));
    }
    Ok(())
}

/// The embedded routines.
pub(crate) fn embed(a: &mut Asm, p: &Program) {
    if any(p) {
        crate::embed(a, PARTS);
    }
}

fn bytes(a: &mut Asm, data: &[u8]) {
    for chunk in data.chunks(16) {
        let list: Vec<String> = chunk.iter().map(|b| format!("${b:02X}")).collect();
        a.op(format!("db {}", list.join(", ")));
    }
}

/// Each sprite's descriptor and tables in ROM0, and its store in ROMX.
pub(crate) fn data(a: &mut Asm, p: &Program, file: &str) -> Result<(), EmitError> {
    if !any(p) {
        return Ok(());
    }
    let banked = a.bank.banked();
    a.section(file, 1, "parts descriptors", "ROM0");
    a.label("PartsDescs");
    for i in 0..parted(p).len() {
        a.op(format!("dw PartsDesc_{i}"));
    }
    for (i, s) in parted(p).iter().enumerate() {
        let art = &s.art;
        let wide = if art.unit_count() <= 255 { 1 } else { 2 };
        let slots = u8::try_from(art.slots.len())
            .map_err(|_| EmitError::Lir(format!("sprite {}: past 255 slots", art.name)))?;
        let tile = u8::try_from(s.first_tile)
            .map_err(|_| EmitError::Lir(format!("sprite {}: slots past tile 255", art.name)))?;
        let bank = if banked {
            format!("BANK(PartsStore_{i})")
        } else {
            "1".to_owned()
        };
        a.label(format!("PartsDesc_{i}"));
        a.op(format!(
            "db {}, {slots}, {tile}, {wide}",
            art.variants.len()
        ));
        a.op(format!("dw {}", crate::asm::hex(s.word)));
        a.op(format!("db {bank}"));
        a.op(format!(
            "dw PartsStore_{i}, PartsUnits_{i}, PartsVariants_{i}, PartsTiles_{i}, PartsHeld_{i}"
        ));
        a.label(format!("PartsVariants_{i}"));
        bytes(
            a,
            &art.variants.iter().map(|&v| v as u8).collect::<Vec<_>>(),
        );
        a.label(format!("PartsTiles_{i}"));
        let tiles = (0..art.variants.len())
            .map(|k| {
                u8::try_from(art.part_tiles(k)).map_err(|_| {
                    EmitError::Lir(format!(
                        "sprite {}: part {k} draws in past 255 tiles",
                        art.name
                    ))
                })
            })
            .collect::<Result<Vec<u8>, _>>()?;
        bytes(a, &tiles);
        a.label(format!("PartsHeld_{i}"));
        bytes(a, &s.held.iter().map(|&h| u8::from(h)).collect::<Vec<_>>());
    }
    for (i, s) in parted(p).iter().enumerate() {
        let art = &s.art;
        let wide = art.unit_count() > 255;
        // Banked, a unit the plan places in a switchable bank (Errata 204).
        let owner = format!("parts store {}", art.name);
        if banked {
            a.unit_section((file, 1, &owner), "ROMX", crate::banks::Unit::PartsStore(i));
        } else {
            a.section(file, 1, &owner, crate::rom0::BANK1);
        }
        a.label(format!("PartsStore_{i}"));
        let mut offset = 0usize;
        for slot in &art.slots {
            a.op(format!("dw PartsEntries_{i} + {offset}"));
            a.op(format!("db {}", slot.mask));
            offset += slot.entries.len() * if wide { 2 } else { 1 };
        }
        a.label(format!("PartsEntries_{i}"));
        let mut entries = Vec::new();
        for e in art.slots.iter().flat_map(|s| &s.entries) {
            match (e, wide) {
                (Some(u), false) => entries.push(*u as u8),
                (None, false) => entries.push(0xFF),
                (Some(u), true) => entries.extend(u.to_le_bytes()),
                (None, true) => entries.extend([0xFF, 0xFF]),
            }
        }
        bytes(a, &entries);
        a.label(format!("PartsUnits_{i}"));
        bytes(a, &art.units);
    }
    Ok(())
}

/// `sprite.part = value`, the byte at `look`.
pub(crate) fn set(
    a: &mut Asm,
    p: &Program,
    sprite: u8,
    part: u8,
    look: u16,
    value: &Operand,
) -> Result<(), EmitError> {
    load_byte(a, value, 0);
    match desc_of(p, sprite) {
        Some(d) => {
            a.op(format!("ld b, {d}"));
            a.op(format!("ld c, {part}"));
            a.op("call PartsSet");
        }
        None => a.op(format!("ld [{}], a", crate::asm::hex(look))),
    }
    Ok(())
}

/// `dst = sprite.pending`.
pub(crate) fn pending(
    a: &mut Asm,
    p: &Program,
    sprite: u8,
    dst: &Operand,
) -> Result<(), EmitError> {
    match desc_of(p, sprite) {
        Some(d) => {
            a.op(format!("ld b, {d}"));
            a.op("call PartsPending");
        }
        None => a.op("xor a"),
    }
    store_byte(a, dst, 0)
}
