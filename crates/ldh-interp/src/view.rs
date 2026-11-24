//! Phase 6's view state that the record compares: the camera (04 §7 ▸
//! Camera, as open question 452 recommends) and the tick's drain of the
//! write queue (queue.rs), which a scene start's implicit cut turns into a
//! display-off flush (04 §7 ▸ Scene start), and the map draw a `seamless`
//! start queues instead (question 456).
//!
//! The camera is a `v2` of `px`, at (0, 0) at every scene start, and held
//! to the scene's map at every write: each axis from 0 to the map's size
//! less the screen's, or the hardware background map's for a scene with
//! no map. A map wider than the hardware's is the camera streamer's ring
//! (05 ▸ Camera and streaming; stream.rs), and a camera write in one the
//! streamer does not run stops the run. A clamped write warns,
//! W-CAMERA-CLAMPED, once per statement (04 §7 ▸ Camera; question 520
//! (e), warn.rs).

use ldh_ir::ast::AssetData;
use ldh_tables::{Scalar, Value};
use ldh_target::Write;

use crate::error::{R, Unsupported};
use crate::memory::World;
use crate::model::Model;
use crate::screen::{Cell, map_row};
use crate::value::Val;

/// A `seamless` start's map draw: each row's write and the cells it
/// lands; empty for a scene with no map.
pub type SeamlessDraw = Vec<(Write, Vec<Cell>)>;

/// What a `seamless` start's draw of a map larger than the hardware's
/// stops as.
const DRAW_STREAMER: &str =
    "a seamless start's draw of a map larger than the hardware's (the camera streamer)";

/// What a `seamless` start's draw of a `double` map stops as: it goes to
/// the back buffer and flips, on the lane queue.rs does not build
/// (question 450).
const DRAW_DOUBLE: &str = "a seamless start's draw of a `double` map (the `double` lane)";

/// The camera at a scene's start.
pub fn origin() -> Val {
    Val::Vec2(Value::new(0, Scalar::Px), Value::new(0, Scalar::Px))
}

/// Phase 6's drain: the tick's group closes and one drain of B runs, or,
/// in a `goto`'s tick and the new scene's first, everything queued is
/// applied with the display off.
///
/// After a `seamless` `goto`'s tick, the new scene's map draw opens its
/// first tick's group (queue.rs ▸ seamless_draw).
pub fn drain(model: &Model<'_>, world: &mut World<'_>) -> R<()> {
    let b = &model.profile().write_budget;
    // The scene's tile animation's step, after its own writes (animtiles.rs).
    crate::animtiles::step(model, world);
    // The camera streamer's lines, then tile streaming, each in the room
    // what came before leaves (stream_lines.rs; question 729 (b)).
    crate::stream_lines::catch_up(model, world, world.flushed());
    // The canvases' trickle, in the room the camera's lines leave, ahead
    // of the seamless stream set (canvas.rs).
    crate::canvas::trickle(model, world);
    crate::change::before_drain(model, world);
    // An append's error (a blocked drain's tear, a full queue) stops the
    // run at this drain, whichever way the tick lands.
    world.queue.take_fault()?;
    if world.flushed() {
        world.queue.flush(&mut world.screen);
    } else {
        world.flush_through = None;
        world.queue.drain(b, &mut world.screen)?;
    }
    crate::stream_lines::check_landed(model, world)?;
    crate::change::after_drain(world);
    if let Some(draw) = world.seamless_draw.take() {
        world.queue.seamless_draw(b, &draw, &mut world.screen);
    }
    Ok(())
}

/// A `seamless` start's map draw (question 456): every tile row of the
/// scene's map from the first hardware map's top left, one write a row of
/// the map's width in tiles (a `cell 16` cell row is two), so each row is
/// shaped by the shared function; a scene with no map draws nothing, as
/// the plain start does: the screen is not cleared (question 456 (b),
/// rulings ▸ Eighty-eighth round 5; 04 §3 ▸ Lifecycle). A map larger
/// than the hardware's, or `double`, stops the run as Unsupported. `at`
/// is the scene's name.
pub fn seamless_draw(model: &Model<'_>, world: &World<'_>, at: &str) -> R<SeamlessDraw> {
    let maps = model.profile().maps;
    let map = world
        .scene_map
        .and_then(|a| match &model.typed.assets[a.index()].data {
            AssetData::Map(m) => Some((a, m)),
            _ => None,
        });
    let Some((a, m)) = map else {
        return Ok(Vec::new());
    };
    if m.storage.double {
        return Err(Unsupported::new(DRAW_DOUBLE, at).into());
    }
    let tiles = usize::from(m.cell / 8).max(1);
    let cols = m.rows.first().map_or(0, Vec::len) * tiles;
    let rows = m.rows.len() * tiles;
    if cols > usize::from(maps.width_tiles) || rows > usize::from(maps.height_tiles) {
        return Err(Unsupported::new(DRAW_STREAMER, at).into());
    }
    // Both fit the hardware map's u16 sizes, checked above.
    let (cols, rows) = (cols as u16, rows as u16);
    if cols == 0 {
        return Ok(Vec::new());
    }
    Ok((0..rows)
        .filter_map(|r| {
            let address = maps.cell_address(0, 0, r)?;
            let cells = map_row(m, world.grid(a, m), usize::from(r));
            Some((
                Write {
                    address,
                    length: cols,
                },
                cells,
            ))
        })
        .collect())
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
                crate::stream::ring_needed(model, m).map_err(|what| Unsupported::new(what, at))?;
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
    let Val::Vec2(x, y) = &mut world.camera else {
        return Ok(());
    };
    let mut held = None;
    for (axis, v, max) in [("x", x, max_x), ("y", y, max_y)] {
        let raw = v.raw().clamp(0, max);
        if raw != v.raw() && held.is_none() {
            held = Some((axis, *v, max, raw));
        }
        *v = Value::new(raw, Scalar::Px);
    }
    if let Some((axis, value, max, raw)) = held {
        let scene = model.scenes[world.scene_index].name;
        let n = |r| crate::report::number(r, Scalar::Px);
        let site = world.cur.map(|s| &s.origin);
        world.warnings.warn(
            model.program,
            ldh_diag::Code::CameraClamped,
            site,
            &[
                ("axis", axis),
                ("value", &crate::report::value(value)),
                ("max", &n(max)),
                ("scene", scene),
                ("held", &n(raw)),
            ],
        );
    }
    Ok(())
}
