//! Sprite parts on the ROM (04 §7 ▸ Sprite parts; patterns.md Errata 175
//! to 178): parts.asm's routines, embedded in a program with a parted
//! sprite whose composed art the build holds, a ROM0 index of each
//! sprite's descriptor address and store bank, and its descriptor, tables
//! and store (the units and the slot index) together in ROMX, mapped once
//! around a sprite's reads in a banked program. A part's assignment and
//! `pending` call the routines; a parted sprite the build has no art for
//! keeps only its look's bytes.

use ldh_ir::lir::{Operand, Program, SpriteParts};

use crate::EmitError;
use crate::asm::Asm;
use crate::code::{load_byte, store_byte};

/// The parts routines' assembly.
pub(crate) const PARTS: &str = include_str!("parts.asm");

/// The descriptor's byte offsets, parts.asm's PD_. It lies beside the
/// store, in the same bank, so it names no bank of its own.
const PD: [(&str, u8); 10] = [
    ("PD_PARTS", 0),
    ("PD_SLOTS", 1),
    ("PD_TILE", 2),
    ("PD_WIDE", 3),
    ("PD_WORD", 4),
    ("PD_INDEX", 6),
    ("PD_UNITS", 8),
    ("PD_VARIANTS", 10),
    ("PD_TILES", 12),
    ("PD_HELD", 14),
];

fn parted(p: &Program) -> &[SpriteParts] {
    p.sprites.as_ref().map_or(&[], |s| s.parts.as_slice())
}

/// Whether the program streams a parted sprite's slots.
pub(crate) fn any(p: &Program) -> bool {
    !parted(p).is_empty()
}

/// The index `PartsSet`/`PartsPending` pass for sprite `sprite`, where the
/// build holds its art. `sprite` is the lowering's number for it: its rank
/// among the parted assets, in name order (`SpriteParts::sprite`,
/// `sprite_looks::look_word`). The index is its position in
/// `p.sprites.parts`, the order the backend placed the stores in (kind
/// order), which is what `PartsDescs` and the store labels are numbered by.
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
    if let Some(s) = &p.sound {
        // The gate reads std.sound's own marks, which SoundPublish clears
        // later in the tick (04 §7 ▸ Sprite parts).
        a.op("DEF PARTS_SOUND EQU 1");
        a.op(format!(
            "DEF PARTS_SND_PENDING EQU {}",
            crate::asm::hex(s.pending)
        ));
        a.op(format!(
            "DEF PARTS_SND_FRESH EQU {}",
            crate::asm::hex(s.fresh)
        ));
    }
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

/// Each sprite's index entry in ROM0 (its descriptor's address and its
/// store's bank); its descriptor, its tables and its store in the store's
/// own section, where one mapping reaches them all.
pub(crate) fn data(a: &mut Asm, p: &Program, file: &str) -> Result<(), EmitError> {
    if !any(p) {
        return Ok(());
    }
    let banked = a.bank.banked();
    // `PartsDescs` and its labels are numbered by a sprite's **position**
    // among the parted sprites as `p.sprites.parts` holds them (the kind
    // order `ldh-lower` places them in), because that is what both a call
    // and `PartsStep` pass: `desc_of` turns the lowering's sprite rank into
    // this position, and the stream walks 0..PARTS_N as positions. The
    // interpreter streams in the same order (ldh-ir `sprite_order`).
    a.section(file, 1, "parts descriptors", "ROM0");
    a.label("PartsDescs");
    for i in 0..parted(p).len() {
        a.op(format!("dw PartsDesc_{i}"));
        let bank = if banked {
            format!("BANK(PartsDesc_{i})")
        } else {
            "1".to_owned()
        };
        a.op(format!("db {bank}"));
    }
    for (i, s) in parted(p).iter().enumerate() {
        let art = &s.art;
        let width = if art.unit_count() <= 255 { 1 } else { 2 };
        let wide = width == 2;
        let slots = u8::try_from(art.slots.len())
            .map_err(|_| EmitError::Lir(format!("sprite {}: past 255 slots", art.name)))?;
        let tile = u8::try_from(s.first_tile)
            .map_err(|_| EmitError::Lir(format!("sprite {}: slots past tile 255", art.name)))?;
        // Banked, a unit the plan places in a switchable bank (Errata 204).
        let owner = format!("parts store {}", art.name);
        if banked {
            a.unit_section((file, 1, &owner), "ROMX", crate::banks::Unit::PartsStore(i));
        } else {
            a.section(file, 1, &owner, crate::rom0::BANK1);
        }
        a.label(format!("PartsDesc_{i}"));
        a.op(format!(
            "db {}, {slots}, {tile}, {width}",
            art.variants.len()
        ));
        a.op(format!("dw {}", crate::asm::hex(s.word)));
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
