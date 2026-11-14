//! Phase 6's view state that the record compares: the camera (04 §7 ▸
//! Camera, as open question 452 recommends) and the tick's drain of the
//! write queue (queue.rs), which a scene start's implicit cut turns into a
//! display-off flush (04 §7 ▸ Scene start).
//!
//! The camera is a `v2` of `px`, at (0, 0) at every scene start, and held
//! to the scene's map at every write: each axis from 0 to the map's size
//! less the screen's, or the hardware background map's for a scene with
//! no map. A map larger than the hardware's needs the camera streamer
//! (05 ▸ Camera and streaming), which is not built: a camera write there
//! stops the run. A clamped write's warning (04 §7) has no channel in the
//! interpreter yet.

use ldh_ir::ast::AssetData;
use ldh_tables::{Scalar, Value};

use crate::error::{R, Unsupported};
use crate::memory::World;
use crate::model::Model;
use crate::value::Val;

/// What a camera write in a map larger than the hardware's stops as.
const STREAMER: &str = "a camera move in a map larger than the hardware's (the camera streamer)";

/// The camera at a scene's start.
pub fn origin() -> Val {
    Val::Vec2(Value::new(0, Scalar::Px), Value::new(0, Scalar::Px))
}

/// Phase 6's drain: the tick's group closes and one drain of B runs, or,
/// in a `goto`'s tick and the new scene's first, everything queued is
/// applied with the display off.
pub fn drain(model: &Model<'_>, world: &mut World<'_>) -> R<()> {
    if world.flush_through.is_some_and(|t| world.ticks <= t) {
        world.queue.flush();
        return Ok(());
    }
    world.flush_through = None;
    world.queue.drain(&model.profile().write_budget)?;
    Ok(())
}

/// Holds the camera to the scene's map after a write.
pub fn clamp_camera(model: &Model<'_>, world: &mut World<'_>, at: &str) -> R<()> {
    let p = model.profile();
    let (w, h) = match world.scene_map.map(|a| &model.typed.assets[a.index()].data) {
        Some(AssetData::Map(m)) => {
            let cell = i64::from(m.cell);
            let cols = m.rows.first().map_or(0, Vec::len) as i64;
            let rows = m.rows.len() as i64;
            let tile = i64::from(p.screen.tile_px);
            if cols * cell > i64::from(p.maps.width_tiles) * tile
                || rows * cell > i64::from(p.maps.height_tiles) * tile
            {
                return Err(Unsupported::new(STREAMER, at).into());
            }
            (cols * cell, rows * cell)
        }
        _ => (
            i64::from(p.maps.width_tiles * p.screen.tile_px),
            i64::from(p.maps.height_tiles * p.screen.tile_px),
        ),
    };
    let max_x = (w - i64::from(p.screen.width_px())).max(0) << 8;
    let max_y = (h - i64::from(p.screen.height_px())).max(0) << 8;
    if let Val::Vec2(x, y) = &mut world.camera {
        *x = Value::new(x.raw().clamp(0, max_x), Scalar::Px);
        *y = Value::new(y.raw().clamp(0, max_y), Scalar::Px);
    }
    Ok(())
}
