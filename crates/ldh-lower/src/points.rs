//! Spawn points in the lowering (05 ▸ Spawn points in maps, Revisions 565
//! and 568; leaf wahleh): a map larger than the screen's legend spawns,
//! each made as its cell enters the activation band, its actor despawned
//! once wholly past the despawn line, a point a `kill` spends never made
//! again. The figures are ldh-target's stream.rs's (`band_span`,
//! `despawn_reach`), the geometry the interpreter's stream.rs runs on, so
//! the ROM's table (ldh-gb points.asm) restates no number.

use ldh_ir::ast::{MapCells, MapData};
use ldh_ir::lir;
use ldh_target::Profile;
use ldh_target::stream::{Axis, Scrolls};

use crate::model::Model;
use crate::statics::Statics;

/// The points' state among the program words.
pub(crate) const POINTS: &str = "wPoints";

/// The most points a map may hold: their state stays within a page.
fn most() -> usize {
    (0..=255usize)
        .rev()
        .find(|&n| lir::Points::bytes(n) <= 256)
        .unwrap_or(0)
}

/// The axes map `d` scrolls on: those it is larger than the screen along.
pub(crate) fn scrolls(profile: &Profile, d: &MapData) -> Scrolls {
    let t = usize::from(d.cell / 8).max(1);
    let tiles = |n: usize| u16::try_from(n * t).unwrap_or(u16::MAX);
    profile.scrolls(
        tiles(d.rows.first().map_or(0, Vec::len)),
        tiles(d.rows.len()),
    )
}

/// Whether map `d`'s legend spawns are spawn points: it has some and is
/// larger than the screen (the interpreter's stream.rs ▸ start).
pub(crate) fn has_points(profile: &Profile, d: &MapData) -> bool {
    let s = scrolls(profile, d);
    !d.spawns.is_empty() && (s.x || s.y)
}

/// What the ROM does not build for map `d`'s points, by name; None where
/// it builds them, or the map has none.
pub(crate) fn refused(profile: &Profile, d: &MapData) -> Option<String> {
    if !has_points(profile, d) {
        return None;
    }
    if d.storage.cells == MapCells::Ram {
        // The interpreter stops here too (stream.rs ▸ POINTS_RAM).
        return Some(
            "spawn points in a `ram` map larger than the screen (which the streamer of a shadow does not make, question 80 (4))"
                .into(),
        );
    }
    (d.spawns.len() > most()).then(|| {
        format!(
            "more than {} spawn points in a map larger than the screen (their state's page)",
            most()
        )
    })
}

/// The most points some scene's map holds, 0 for none.
fn max_points(m: &Model<'_>) -> usize {
    let profile = m.profile();
    (0..m.scenes.len())
        .filter_map(|si| crate::scene_maps::options(m, si))
        .flat_map(|(maps, _)| maps)
        .filter_map(|a| match &m.p.assets.get(a.index())?.data {
            ldh_ir::ast::AssetData::Map(d) => Some(d),
            _ => None,
        })
        .filter(|d| has_points(profile, d))
        .map(|d| d.spawns.len())
        .max()
        .unwrap_or(0)
}

/// Whether some scene can show a map with spawn points, whose despawns
/// read the camera and end actors.
pub(crate) fn any(m: &Model<'_>) -> bool {
    max_points(m) > 0
}

/// The points' program word, after the camera's, when some map has them.
pub(crate) fn words(m: &Model<'_>) -> Vec<(String, u16)> {
    match max_points(m) {
        0 => Vec::new(),
        n => vec![(POINTS.to_owned(), lir::Points::bytes(n))],
    }
}

/// A legend spawn's figures the table needs beside its `LegendSpawn`: the
/// group it fills, whether that group is a `recycle` pool, its kind's
/// size, and `pos`'s x and y offsets in the slot.
pub(crate) struct Spawned {
    pub group: usize,
    pub recycle: bool,
    pub size: (u16, u16),
    pub pos: [u16; 2],
}

/// Map `d`'s points, one per legend spawn in `spawned`, in legend order;
/// refuses points that can fill a `recycle` pool, whose replacement of
/// its oldest member the ROM does not build: one point has at most one
/// actor, so points no more than its slots never fill it.
pub(crate) fn table(
    profile: &Profile,
    statics: &Statics,
    d: &MapData,
    spawned: &[Spawned],
) -> Result<lir::Points, String> {
    for s in spawned.iter().filter(|s| s.recycle) {
        let n = spawned.iter().filter(|x| x.group == s.group).count();
        if n > usize::from(statics.groups[s.group].capacity) {
            return Err(
                "spawn points that can fill a `recycle` pool (its replacement of the oldest member)"
                    .into(),
            );
        }
    }
    let sc = scrolls(profile, d);
    let cell = i64::from(d.cell);
    let clip = |v: i64| v.clamp(0, i64::from(u16::MAX)) as u16;
    let points = d
        .spawns
        .iter()
        .zip(spawned)
        .map(|(s, k)| {
            let at = [i64::from(s.col) * cell, i64::from(s.row) * cell];
            let size = [i64::from(k.size.0), i64::from(k.size.1)];
            let mut band = [[0, u16::MAX]; 2];
            let mut despawn = [[0, 0]; 2];
            for (i, (axis, on)) in [(Axis::X, sc.x), (Axis::Y, sc.y)].into_iter().enumerate() {
                if on {
                    let r = profile.band_span(axis, at[i], cell);
                    band[i] = [clip(r.start), clip(r.end)];
                }
                let (behind, ahead) = profile.despawn_reach(axis, size[i]);
                despawn[i] = [clip(behind), clip(ahead)];
            }
            lir::Point {
                band,
                at_start: profile.in_band(sc, (0, 0), (at[0], at[1]), (cell, cell)),
                pos: k.pos,
                despawn,
            }
        })
        .collect();
    Ok(lir::Points {
        scrolls: [sc.x, sc.y],
        points,
    })
}
