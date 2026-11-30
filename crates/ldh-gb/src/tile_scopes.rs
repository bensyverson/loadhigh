//! Background tiles scoped to scenes on the ROM (tile_scopes.asm; 04 §7 ▸
//! Tile data under `seamless`; 06 ▸ Memory layout ▸ VRAM, Revision 1929):
//! the routines, embedded in a program whose tilesets total more than the
//! background holds, and the tables they read, each tileset's descriptor
//! and each scene's list of the tilesets it holds. A program whose
//! tilesets are all resident emits none of it.

use ldh_ir::lir::{Program, SlotSet, TileScopes};

use crate::EmitError;
use crate::asm::Asm;

/// The routines' assembly.
pub(crate) const TILE_SCOPES: &str = include_str!("tile_scopes.asm");

/// The scopes the program has, if any.
pub(crate) fn of(p: &Program) -> Option<&TileScopes> {
    p.tile_scopes.as_ref()
}

/// Whether the program scopes its tilesets to scenes.
pub(crate) fn any(p: &Program) -> bool {
    of(p).is_some()
}

/// Whether a seamless change streams the scoped tilesets.
pub(crate) fn streams(p: &Program) -> bool {
    any(p) && crate::seamless::any(p)
}

/// The constants tile_scopes.asm reads, before the hardware layer.
pub(crate) fn constants(a: &mut Asm, p: &Program) -> Result<(), EmitError> {
    if !any(p) {
        return Ok(());
    }
    if p.memory.symbol("wTiles").is_none() {
        return Err(EmitError::Lir("scoped tilesets with no `wTiles`".into()));
    }
    a.op("DEF TSCOPES EQU 1");
    if streams(p) {
        a.op("DEF TSTREAM EQU 1");
    }
    if a.bank.banked() {
        a.op("DEF TSCOPES_BANKED EQU 1");
    }
    Ok(())
}

/// The routines, after seamless.asm's constants.
pub(crate) fn embed(a: &mut Asm, p: &Program) {
    if any(p) {
        crate::embed(a, TILE_SCOPES);
    }
}

/// The sets a scene loads: those of its list with tiles to move.
fn loads<'a>(sc: &'a TileScopes, scene: usize) -> impl Iterator<Item = usize> + 'a {
    sc.scenes[scene]
        .iter()
        .copied()
        .filter(|&s| sc.sets[s].tiles > 0)
}

fn byte(set: &SlotSet) -> Result<u8, EmitError> {
    u8::try_from(set.tiles).map_err(|_| {
        EmitError::Lir(format!(
            "tileset {} of {} tiles past the 255 one byte counts",
            set.tileset, set.tiles
        ))
    })
}

/// `SetDescs`, `SceneSetLists` and the blank tile, in ROM0.
pub(crate) fn data(a: &mut Asm, p: &Program, file: &str) -> Result<(), EmitError> {
    let Some(sc) = of(p) else { return Ok(()) };
    let banked = a.bank.banked();
    a.section(file, 1, "tile scopes", "ROM0");
    a.label("SetDescs");
    for set in &sc.sets {
        let tiles = byte(set)?;
        match set.run {
            Some(run) => {
                let label = crate::tilesets::label(run);
                let bank = if banked {
                    format!("BANK({label})")
                } else {
                    "1".to_owned()
                };
                a.op(format!("dw {label}"));
                a.op(format!("db {}, {tiles}, {bank}, 16", set.first));
            }
            None => {
                a.op("dw TileBlank");
                a.op(format!("db {}, {tiles}, 1, 0", set.first));
            }
        }
    }
    a.label("SceneSetLists");
    for si in 0..sc.scenes.len() {
        a.op(format!("dw SceneSets_{si}"));
    }
    for (si, scene) in p.scenes.iter().enumerate().take(sc.scenes.len()) {
        a.label(format!("SceneSets_{si}"));
        let held: Vec<usize> = loads(sc, si).collect();
        if held.len() > ldh_ir::tile_slots::MAX_SCENE_SETS {
            return Err(EmitError::Lir(format!(
                "scene {} holds {} tilesets",
                scene.name,
                held.len()
            )));
        }
        let list: Vec<String> = held.iter().map(usize::to_string).collect();
        a.op(format!(
            "db {}{}",
            held.len(),
            list.iter().map(|s| format!(", {s}")).collect::<String>()
        ));
    }
    a.label("TileBlank");
    a.op("ds 16, 0");
    Ok(())
}
