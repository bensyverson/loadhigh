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
        for (address, at, n) in ldh_ir::lir::background_runs(u16::from(r.first), r.tiles.len() / 16)
        {
            let to = usize::from(address - ldh::test_rom_look::TILE_DATA);
            v[to..to + n * 16].copy_from_slice(&r.tiles[at * 16..(at + n) * 16]);
        }
    }
    v
}

/// Where background tile `id`'s 16 bytes start in the tile data window.
fn offset(id: u8) -> usize {
    usize::from(ldh_ir::lir::background_address(id) - ldh::test_rom_look::TILE_DATA)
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
    looks
        .power_on(&vram(&lowered.lir), "Level")
        .expect("agrees");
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
    let path = diverged(looks.power_on(&vram(&forgot), "Level"));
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
    // the boot logo's tile in it diverges (job nAfYnz). This models the
    // look check on a LIR; a built no-queue ROM is the next test's.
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
    data[offset(1)..offset(1) + 16].copy_from_slice(&[
        0xF0, 0, 0xF0, 0, 0xFC, 0, 0xFC, 0, 0xF3, 0, 0xF3, 0, 0, 0, 0, 0,
    ]);
    let path = diverged(looks.cells(3, &[(0x9800, None)], &logo, &data));
    assert!(path.contains("$9800"), "{path}");
    looks
        .cells(3, &[(0x9800, None)], &vec![0u8; 0x800], &data)
        .expect("tile 0, blank, agrees");
}

/// A tileset strip of `kinds` 8-pixel kinds, each drawing different.
fn strip(kinds: usize) -> Vec<u8> {
    let mut shades = Vec::new();
    for y in 0..8 {
        for k in 0..kinds {
            for x in 0..8 {
                shades.push(match k % 3 {
                    0 if x == 0 || y == 0 || x == 7 || y == 7 => 3,
                    0 => 1,
                    1 if x == y => 3,
                    1 => 0,
                    _ if (x + y) % 2 == 0 => 3,
                    _ => 1,
                });
            }
        }
    }
    ldh_assets::png::encode((8 * kinds) as u16, 8, &shades)
}

/// A game whose map is only read (`tile_at`): a tileset's tiles to load
/// and no scene that shows a map, so no write queue (review rv271 F1).
fn no_queue_game(dir: &Path) {
    let _ = std::fs::remove_dir_all(dir);
    std::fs::create_dir_all(dir.join("assets/tiles")).unwrap();
    std::fs::create_dir_all(dir.join(".gbcli")).unwrap();
    std::fs::write(dir.join("assets/tiles/ts.png"), strip(3)).unwrap();
    let mut text = String::from(
        "game G { target: dmg, edition: 1 }\n\
         tiles ts (grass, w1, w2)\n\
         map m cell 8 legend { '.': grass, 'w': w1 } \"\"\"\n..ww\nww..\n\"\"\"\n\
         var x: u8 = 0\n\
         scene S {\n  loop {\n    if tile_at(m, 1, 0) == ts.w1 { x = 1 }\n    yield\n  }\n}\n\
         start S\n",
    );
    for n in 1..=4 {
        text.push_str(&format!("test T{n} \"after {n}\" {{\n  tick {n}\n}}\n"));
    }
    std::fs::write(dir.join("g.ldh"), text).unwrap();
}

#[test]
fn a_built_rom_with_tiles_and_no_write_queue_loads_them_whole() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("tile-looks-no-queue");
    no_queue_game(&dir);
    let path = dir.join("g.ldh");
    let path = path.to_str().unwrap();
    // The program is the case it claims: tile data to load, no queue.
    let g = ldh::game::load(path, None).unwrap();
    let checked = ldh::game::check(path, &g).unwrap();
    let lowered =
        ldh::build::lower_and_emit_from(&bin, path, &checked, &ldh_opt::Passes::all(), None)
            .unwrap();
    assert!(lowered.lir.queue.is_none(), "no write queue");
    assert!(!lowered.lir.tile_runs.is_empty(), "tiles to load");
    // The ROM holds the interpreter's tile data at power-on and its cells
    // blank after every tick: ProgramInit copies with the display off.
    let o = std::process::Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args(["test", "g.ldh", "--on", "both"])
        .current_dir(&dir)
        .env("LDH_GBCLI", &bin)
        .output()
        .unwrap();
    let out = format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    );
    assert!(
        out.contains("4 tests on both: 4 pass, 0 fail, 0 diverged, 0 skipped, 0 rom-only, 0 error"),
        "{out}"
    );
}
