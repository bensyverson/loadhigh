//! Tilesets on the ROM (04 §7 ▸ Scene start; 09 ▸ Shared types across the
//! seam): each map tileset's tiles, loaded at power-on with the display
//! off at the background id its maps' `first_tile` names, as a font's glyphs are
//! (fonts.rs), so every cell of a map shows the pixels the interpreter
//! draws. All of a game's tilesets are resident, each in the slots the
//! lowering gave it (ldh-lower maps.rs), so a scene change swaps no tile
//! data.

use ldh_ir::lir::{Program, background_runs};

use crate::asm::{Asm, hex};
use crate::banks::Unit;

/// tile_copy.asm, embedded where a font's or a tileset's tiles load.
pub(crate) const TILE_COPY: &str = include_str!("tile_copy.asm");

/// The bytes of one tile.
const TILE_BYTES: u32 = ldh_ir::lir::TILE_BYTES as u32;

pub(crate) fn label(run: usize) -> String {
    format!("TilesetTiles{run}")
}

/// Whether tile_copy.asm is needed.
pub(crate) fn copy_needed(p: &Program) -> bool {
    crate::fonts::has_tiles(p) || !p.tile_runs.is_empty()
}

/// ProgramInit's part, the display off: each tileset's tiles into video
/// memory at its first tile, in a banked program with the run's bank
/// mapped around the copy, the caller's mapped again after (as a
/// trampoline does).
pub(crate) fn init(a: &mut Asm, p: &Program) {
    // Scoped tilesets load with their scenes (tile_scopes.asm): here only
    // the start scene's, so power-on's video memory holds the tiles its
    // first frame shows (its scene start loads them again, with the
    // display still off).
    if p.tile_scopes.is_some() {
        a.op(format!("ld a, {}", p.start));
        a.op("ld [wScene], a");
        a.op("call SceneTiles");
        return;
    }
    let banked = a.bank.banked();
    for (i, run) in p.tile_runs.iter().enumerate() {
        if run.tiles.is_empty() {
            continue;
        }
        if banked {
            a.op("ldh a, [hCurBank]");
            a.op("push af");
            a.op(format!("ld a, BANK({})", label(i)));
            a.op("ldh [hCurBank], a");
            a.op("ld [rROMB0], a");
        }
        a.op(format!("ld hl, {}", label(i)));
        // A run whose ids cross 127 and 128 lies in two places; HL carries
        // on from one copy to the next.
        for (address, _, tiles) in
            background_runs(u16::from(run.first), run.tiles.len() / TILE_BYTES as usize)
        {
            a.op(format!("ld de, {}", hex(address)));
            a.op(format!("ld bc, {}", tiles * TILE_BYTES as usize));
            a.op("call CopyTiles");
        }
        if banked {
            a.op("pop af");
            a.op("ldh [hCurBank], a");
            a.op("ld [rROMB0], a");
        }
    }
}

/// Each tileset's tiles, in bank 1 where the layout is unbanked (ROM0 is
/// the scarcer), else a unit the plan places in a switchable bank.
pub(crate) fn data(a: &mut Asm, p: &Program, file: &str) {
    let banked = a.bank.banked();
    for (i, run) in p.tile_runs.iter().enumerate() {
        if run.tiles.is_empty() {
            continue;
        }
        let owner = format!("tileset {}", run.tileset);
        if banked {
            a.unit_section((file, 1, &owner), "ROMX", Unit::Tiles(i));
        } else {
            a.section(file, 1, &owner, crate::rom0::BANK1);
        }
        a.label(label(i));
        for row in run.tiles.chunks(16) {
            let bytes: Vec<String> = row.iter().map(u8::to_string).collect();
            a.op(format!("db {}", bytes.join(", ")));
        }
    }
}
