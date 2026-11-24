//! Leaf RqAfSP: `ldh test --on both` holds the ROM's tile data to the
//! interpreter's art (test_rom_look.rs). The two checks are tried here on
//! the video memory a ROM would hold, without running one: the tiles its
//! LIR loads at power-on are what the art gives, a tileset the lowering
//! forgot to load is not, and a cell's tile must hold the pixels the
//! interpreter draws for the cell. The game is `shot_game/`, which has a
//! tileset (`ts`, a blank kind and a solid one), a map of them, a sprite
//! and a fixed font. Each case needs gbcli for the art: without one it
//! says so and passes.

use std::path::Path;

use ldh::test_rom_look::{Looks, TILE_DATA_LEN};
use ldh_interp::{Cell, RomOutcome};

use crate::rv102_probes::gbcli;

/// The video memory a ROM holding `lir`'s tile runs has, nothing else
/// loaded.
fn vram(lir: &ldh_ir::lir::Program) -> Vec<u8> {
    let mut v = vec![0u8; TILE_DATA_LEN as usize];
    for r in &lir.tile_runs {
        let at = usize::from(r.first) * 16;
        v[at..at + r.tiles.len()].copy_from_slice(&r.tiles);
    }
    v
}

fn lowered() -> Option<(ldh::build::Lowered, ldh_ir::ast::Program)> {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return None;
    };
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/it/shot_game");
    let path = dir.to_str().unwrap();
    let g = ldh::game::load(path, None).unwrap();
    let checked = ldh::game::check(path, &g).unwrap();
    let lowered =
        ldh::build::lower_and_emit_from(&bin, path, &checked, &ldh_opt::Passes::all(), None)
            .unwrap();
    Some((lowered, checked.runnable().unwrap().clone()))
}

fn looks_of(lowered: &ldh::build::Lowered, typed: &ldh_ir::ast::Program) -> Looks {
    let mut looks = Looks::new(&lowered.lir, typed);
    looks.set_art(lowered.art.clone());
    looks
}

fn diverged(out: Result<(), RomOutcome>) -> String {
    match out {
        Err(RomOutcome::Diverged { path, .. }) => path,
        other => panic!("expected a divergence, found {other:?}"),
    }
}

#[test]
fn the_tiles_a_rom_loads_at_power_on_are_the_arts() {
    let Some((lowered, typed)) = lowered() else {
        return;
    };
    assert!(
        !lowered.lir.tile_runs.is_empty(),
        "the LIR loads the tileset"
    );
    let looks = looks_of(&lowered, &typed);
    looks.power_on(&vram(&lowered.lir)).expect("agrees");
}

#[test]
fn a_rom_that_never_loaded_a_tilesets_art_diverges_at_power_on() {
    let Some((lowered, typed)) = lowered() else {
        return;
    };
    let looks = looks_of(&lowered, &typed);
    // The lowering that forgot the run: the maps name tiles, none holds
    // pixels.
    let mut forgot = lowered.lir.clone();
    forgot.tile_runs.clear();
    let path = diverged(looks.power_on(&vram(&forgot)));
    assert!(path.contains("tileset ts"), "{path}");
}

#[test]
fn a_tile_that_holds_other_pixels_than_the_interpreters_diverges() {
    let Some((lowered, typed)) = lowered() else {
        return;
    };
    let looks = looks_of(&lowered, &typed);
    let maps = {
        let mut m = vec![0u8; 0x800];
        m[0] = lowered.lir.maps[0].first_tile + 1;
        m
    };
    let wall = Cell::Tile {
        tiles: typed
            .assets
            .iter()
            .position(|a| a.name == "ts")
            .map(|i| ldh_ir::ast::AssetId(i as u32))
            .unwrap(),
        kind: 1,
        cell16: false,
        col: 0,
        row: 0,
    };
    let good = vram(&lowered.lir);
    looks
        .cells(3, &[(0x9800, Some(wall))], &maps, &good)
        .expect("agrees");
    // Blank where the interpreter draws a wall.
    let path = diverged(looks.cells(3, &[(0x9800, Some(wall))], &maps, &vec![0; good.len()]));
    assert!(path.contains("$9800"), "{path}");
    // A cell the interpreter never wrote is blank on the ROM.
    diverged(looks.cells(3, &[(0x9800, None)], &maps, &good));
}

#[test]
fn a_never_written_cell_is_held_blank_in_a_program_with_no_write_queue_too() {
    let Some((lowered, typed)) = lowered() else {
        return;
    };
    // The same program with its queue taken away: start-up clears video
    // memory in every program (runtime.asm ▸ Start), so the cell the
    // interpreter never wrote is blank here as well, and a ROM that keeps
    // the boot logo's tile in it diverges (job nAfYnz).
    let mut lir = lowered.lir.clone();
    lir.queue = None;
    let mut looks = Looks::new(&lir, &typed);
    looks.set_art(lowered.art.clone());
    let logo = {
        let mut m = vec![0u8; 0x800];
        m[0] = 1;
        m
    };
    let mut data = vec![0u8; TILE_DATA_LEN as usize];
    data[16..32].copy_from_slice(&[
        0xF0, 0, 0xF0, 0, 0xFC, 0, 0xFC, 0, 0xF3, 0, 0xF3, 0, 0, 0, 0, 0,
    ]);
    let path = diverged(looks.cells(3, &[(0x9800, None)], &logo, &data));
    assert!(path.contains("$9800"), "{path}");
    looks
        .cells(3, &[(0x9800, None)], &vec![0u8; 0x800], &data)
        .expect("tile 0, blank, agrees");
}
