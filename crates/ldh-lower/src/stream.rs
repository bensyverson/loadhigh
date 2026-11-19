//! The camera streamer in the lowering (05 ▸ Camera and streaming,
//! Revision 567; leaf PScoJV): which shown maps it runs, and its figures
//! as LIR, each taken from ldh-target's stream.rs, the geometry the
//! interpreter's stream_lines.rs runs on, so the ROM's ring and due list
//! (ldh-gb stream.asm) restate no number. The interpreter's twin of
//! [`ringed`] is ldh-interp stream.rs ▸ ring_needed.

use ldh_ir::ast::{AssetData, MapCells, MapData};
use ldh_ir::lir;
use ldh_target::Profile;
use ldh_target::stream::{Axis, RING_BEHIND};

use crate::model::Model;

/// The streamer's state among the program words.
pub(crate) const STREAM: &str = "wStream";

/// Map `d`'s size in hardware tiles, columns then rows.
fn tiles(d: &MapData) -> (u16, u16) {
    let t = usize::from(d.cell / 8).max(1);
    let cols = d.rows.first().map_or(0, Vec::len) * t;
    // A lowered map is at most 255 cells a side (maps.rs).
    (
        u16::try_from(cols).unwrap_or(u16::MAX),
        u16::try_from(d.rows.len() * t).unwrap_or(u16::MAX),
    )
}

/// Whether map `d` is held as a ring: true for one longer than the
/// hardware map on an axis that the streamer runs, false for one the
/// hardware map holds whole, and what is not built for one past the
/// hardware map it does not run (a `ram` map, drawn from its shadow by
/// question 80 (4); a `double` or `cell 16` one).
pub(crate) fn ringed(profile: &Profile, d: &MapData) -> Result<bool, &'static str> {
    let (cols, rows) = tiles(d);
    if !profile.ringed(Axis::X, cols) && !profile.ringed(Axis::Y, rows) {
        return Ok(false);
    }
    if d.storage.cells == MapCells::Ram {
        Err(
            "a `ram` map larger than the hardware's tile map (the camera streamer drawing its shadow, question 80 (4))",
        )
    } else if d.storage.double {
        Err("a `double` map larger than the hardware's tile map (the camera streamer's)")
    } else if d.cell != 8 {
        Err("a `cell 16` map larger than the hardware's tile map (the camera streamer's)")
    } else {
        Ok(true)
    }
}

/// The maps some scene can show that the streamer runs, each once.
fn streamed<'a>(m: &Model<'a>) -> Vec<(ldh_ir::ast::AssetId, &'a MapData)> {
    let profile = m.profile();
    let mut out: Vec<(ldh_ir::ast::AssetId, &MapData)> = Vec::new();
    for si in 0..m.scenes.len() {
        let Some((maps, _)) = crate::scene_maps::options(m, si) else {
            continue;
        };
        for a in maps {
            let Some(AssetData::Map(d)) = m.p.assets.get(a.index()).map(|x| &x.data) else {
                continue;
            };
            if ringed(profile, d) == Ok(true) && !out.iter().any(|(x, _)| *x == a) {
                out.push((a, d));
            }
        }
    }
    out
}

/// Whether some scene shows a map the streamer runs, which keeps the
/// camera (camera.rs ▸ place) even where no code names it.
pub(crate) fn any(m: &Model<'_>) -> bool {
    !streamed(m).is_empty()
}

/// The due list's capacity: the ring's length on each axis some streamed
/// map is ringed along, since a due line is one the ring holds and is due
/// once.
fn due(m: &Model<'_>) -> u8 {
    let p = m.profile();
    let maps = streamed(m);
    let len = |axis: Axis| {
        let on = maps.iter().any(|(_, d)| {
            let (c, r) = tiles(d);
            p.ringed(axis, if axis == Axis::X { c } else { r })
        });
        if on { p.ring_len(axis) } else { 0 }
    };
    // Two rings of 32 at most.
    (len(Axis::X) + len(Axis::Y)) as u8
}

/// The streamer's program words, after the camera's: its state.
pub(crate) fn words(m: &Model<'_>) -> Vec<(String, u16)> {
    if any(m) {
        let ring = m.profile().ring_len(Axis::X) as u8;
        vec![(STREAM.to_owned(), lir::Stream::bytes(due(m), ring))]
    } else {
        Vec::new()
    }
}

/// The streamer as LIR, when some scene shows a map it runs.
pub(crate) fn stream(m: &Model<'_>) -> Option<lir::Stream> {
    let maps = streamed(m);
    if maps.is_empty() {
        return None;
    }
    let p = m.profile();
    let count =
        m.p.assets
            .iter()
            .filter(|d| matches!(d.data, AssetData::Map(_)))
            .count();
    let mut by_handle = vec![None; count];
    for (a, d) in &maps {
        let (cols, rows) = tiles(d);
        let last = |axis: Axis, len: u16| {
            // The ring's first line with the camera past the map's end: its
            // last, within 0 to 223 (a lowered map is at most 255 cells).
            p.ringed(axis, len)
                .then(|| p.ring_start(axis, i64::MAX / 2, len) as u8)
        };
        if let Some(h) = crate::maps::handle(m.p, *a) {
            by_handle[h] = Some([last(Axis::X, cols), last(Axis::Y, rows)]);
        }
    }
    Some(lir::Stream {
        // Both axes' rings are the hardware map's 32 on every target the
        // backend builds; ldh-gb asserts it.
        ring: p.ring_len(Axis::X) as u8,
        behind: RING_BEHIND as u8,
        tile_px: p.screen.tile_px as u8,
        // Every profile has a first hardware map.
        origin: p.maps.cell_address(0, 0, 0).unwrap_or(0),
        due: due(m),
        maps: by_handle,
        tear: (0..m.scenes.len())
            .map(|si| m.p.scenes[m.scenes[si].index()].allow_tear)
            .collect(),
    })
}
