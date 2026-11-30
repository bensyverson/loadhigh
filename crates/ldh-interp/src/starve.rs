//! Both streams make progress, the seamless tileset set's (change.rs) and
//! the sprites' parts' (parts.rs): a stream that has queued nothing for
//! [`STREAM_STARVE_TICKS`] ticks in a row while something waits takes a
//! frame of its own at the next tick's start (04 §7 ▸ Sprite parts; ▸ Tile
//! data under `seamless`). The interpreter's twin of ldh-gb's starve.asm.

use ldh_tables::STREAM_STARVE_TICKS;

use crate::memory::World;
use crate::model::Model;
use crate::queue::Append;

/// Each stream's ticks in a row that queued nothing while something waited.
#[derive(Clone, Copy, Debug, Default)]
pub struct Starved {
    /// The cartridge's `hPartsStarved`.
    pub parts: u8,
    /// The cartridge's `hTilesStarved`.
    pub tiles: u8,
}

/// A stream's count at phase 6's end, after it queued `queued` of what
/// waits, or nothing: a tick that queued nothing while something `waiting`
/// counts one, up to [`STREAM_STARVE_TICKS`].
pub(crate) fn count(starved: &mut u8, queued: u32, waiting: bool) {
    *starved = if queued > 0 || !waiting {
        0
    } else {
        STREAM_STARVE_TICKS.min(*starved + 1)
    };
}

/// A tick's start, the cartridge's `StreamDue`: where a stream's count is at
/// the limit, what earlier ticks left queued drains, then each stream that
/// has counted at all queues its share of an empty tick, the tileset's
/// tiles ahead of a part unit, and they drain alone. Together they charge no
/// more than B, so no group is applied in part and no queue grows. A tick
/// that starts with the display off has no such frame (a faded cut's armed
/// tick starts with it on), and the tick after a `seamless` start, which
/// opens with the map draw, leaves it to the next.
pub(crate) fn force(model: &Model<'_>, world: &mut World<'_>) {
    let counts = world.starved;
    if counts.tiles.max(counts.parts) < STREAM_STARVE_TICKS {
        return;
    }
    let off = world.flushed() && !crate::cut::arms_in_this_tick(world);
    if off || world.queue.draw_open() {
        return;
    }
    let b = &model.profile().write_budget;
    world.queue.drain_between_ticks(b, &mut world.screen);
    let how = Append::default();
    if counts.tiles > 0 {
        let tiles = crate::change::take(model, world, b.group_header);
        crate::change::queue_tiles(model, world, tiles, how);
        world.starved.tiles = 0;
    }
    if counts.parts > 0 {
        let took = crate::parts::take(model, world, 2);
        crate::parts::queue_units(model, world, took / 2, how);
        world.starved.parts = 0;
    }
    world.queue.drain_between_ticks(b, &mut world.screen);
    // The drains may have landed what a seamless change was `loading`.
    crate::change::after_drain(world);
}
