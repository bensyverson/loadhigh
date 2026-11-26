//! Background tile animation (04 §7 ▸ Background tile animation; 06 ▸
//! Memory layout ▸ Tile animation, Revision 1771): the declarations of the
//! scene's map's tileset step in phase 6, each step a write of a base's
//! tile data in the visible lane, as the shared schedule
//! ([`ldh_ir::animtiles`]) orders them and the cartridge's `animtiles.asm`
//! runs it.
//!
//! - **The tick**: `Runner::reset` in the scene's first tick (every base's
//!   frame 0, behind a plain start's implicit cut unbudgeted), `step` in
//!   each tick after. A tick that started a scene in its phase 5 is the
//!   old scene's: its declarations step and land with that tick's group,
//!   and the new scene's first tick is the next. A cut body's `goto` runs
//!   between ticks, so its next tick is the new scene's first.
//! - **The write** is one entry of the base's tile data, 16 bytes a tile
//!   and a `cell 16` kind's four in one, charged length + E, in the slot
//!   the base's kind numbers (a kind takes `cell / 8` squared slots), which
//!   the lowering keeps a multiple of the entry's size from the start of
//!   the video memory, so no entry crosses a page. It lands the frame in
//!   the screen ([`crate::screen::Screen::land_frame`]), which the
//!   framebuffer and a ROM's tile data are held to.
//! - **A scene that starts another in its own first tick** takes no tick
//!   of its own: it was never installed, so it writes no frame 0.
//!
//! Phase 6 runs this after the scene's own writes and before the camera
//! streamer's lines (view.rs ▸ drain).

use ldh_ir::animtiles::{Runner, declarations};
use ldh_ir::ast::AssetData;
use ldh_target::Write;

use crate::memory::World;
use crate::model::Model;
use crate::queue::Append;

/// A scene's runner and the tiles each of its bases takes.
#[derive(Clone, Debug, Default)]
pub struct Scene {
    runner: Runner,
    /// Hardware tiles a base is: 1 for `cell 8`, 4 for `cell 16`.
    tiles: u16,
}

/// The animation's state between ticks.
#[derive(Clone, Debug, Default)]
pub struct Anim {
    /// The scene that ticks now, and whether its first tick is still to
    /// come (its frame 0 is still to write).
    current: Option<(Scene, bool)>,
    /// The scene a start made, installed at the next tick that did not
    /// itself start a scene.
    next: Option<Scene>,
    /// A `goto` started a scene in this tick's phase 5.
    started: bool,
}

impl Anim {
    /// A `goto` in phase 5 started a scene: this tick is the old one's.
    pub fn started_in_phase5(&mut self) {
        self.started = true;
    }
}

/// A scene start: its runner waits to be installed at its first tick.
/// `world.scene_map` is chosen by now.
pub fn scene_start(model: &Model<'_>, world: &mut World<'_>) {
    let map = world
        .scene_map
        .and_then(|a| match &model.typed.assets[a.index()].data {
            AssetData::Map(m) => Some(m),
            _ => None,
        });
    let scene = map.map_or_else(Scene::default, |m| {
        let side = u16::from((m.cell / 8).max(1));
        Scene {
            runner: Runner::new(declarations(model.typed, m.tileset)),
            tiles: side * side,
        }
    });
    world.anim.next = Some(scene);
}

/// Phase 6's steps, queued in the visible lane ahead of the camera's
/// lines.
pub fn step(model: &Model<'_>, world: &mut World<'_>) {
    let started = std::mem::take(&mut world.anim.started);
    if !started && let Some(next) = world.anim.next.take() {
        world.anim.current = Some((next, true));
    }
    let Some((scene, first)) = &mut world.anim.current else {
        return;
    };
    if scene.runner.is_empty() {
        *first = false;
        return;
    }
    let writes = if std::mem::take(first) {
        scene.runner.reset()
    } else {
        scene.runner.step()
    };
    let tiles = scene.tiles;
    let p = model.profile();
    let b = &p.write_budget;
    let how = Append {
        flushed: world.flushed(),
        ..Append::default()
    };
    for f in writes {
        let slot = (f.base * tiles) % p.vram.tiles;
        let Some(address) = p.vram.tile_address(slot) else {
            continue;
        };
        let w = Write {
            address,
            length: tiles * p.vram.tile_bytes,
        };
        world.queue.write_frame(b, w, how, f, &mut world.screen);
    }
}
