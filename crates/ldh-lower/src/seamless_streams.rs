//! W-SEAMLESS-STREAMS's facts (04 §7 ▸ Tile data under `seamless`,
//! Revision 26; 08): each `goto X seamless` with no `fade` whose change
//! streams tiles, from the shared tile slots (ldh-ir tile_slots.rs). A goto
//! in a kind's script, or a proc several scenes run, is one change for each
//! scene it can run in; the warning is for the one that streams most.

use ldh_ir::ast::{Origin, StmtKind};

use crate::LowerError;
use crate::model::Model;

/// One seamless goto, unfaded, whose change streams tiles in view of the
/// old screen.
#[derive(Clone, Debug)]
pub struct SeamlessStream {
    /// The scene it goes to.
    pub scene: String,
    /// The goto statement.
    pub origin: Origin,
    /// The most tiles its change streams, of any scene it can run in.
    pub tiles: usize,
    /// The ticks that takes with nothing else written (4 a tick on
    /// `dmg`, the profile's stream limit).
    pub ticks: usize,
}

/// Every unfaded seamless goto of the program whose change streams, in
/// source order.
pub fn seamless_streams(
    checked: &ldh_check::Checked<'_>,
) -> Result<Vec<SeamlessStream>, LowerError> {
    let m = Model::new(checked)?;
    let Ok(slots) = ldh_ir::tile_slots::place(m.p, usize::from(ldh_ir::lir::FIRST_GLYPH)) else {
        return Ok(Vec::new());
    };
    if !slots.scoped {
        return Ok(Vec::new());
    }
    let groups = crate::slot_groups::groups(&m)?;
    let profile = m.profile();
    let b = &profile.write_budget;
    // Tiles a tick streams when nothing else is written: the header only,
    // and at most the profile's stream limit.
    let per_tick = b
        .tiles_share(profile.vram.tile_bytes, b.group_header)
        .max(1) as usize;
    // Each trail's goto statements, by the scenes (walk order) its owner
    // can run in.
    let mut owners: Vec<(Vec<usize>, &ldh_ir::ast::Block)> = Vec::new();
    for (si, trails) in m.scene_trails.iter().enumerate() {
        for t in trails.iter().filter(|t| !t.is_branch()) {
            owners.push((vec![si], t.block));
        }
    }
    for (k, trails) in m.kind_trails.iter().enumerate() {
        let scenes: Vec<usize> = groups
            .iter()
            .filter(|g| g.kind == k)
            .flat_map(|g| g.scenes.iter().copied())
            .collect();
        for t in trails.iter().filter(|t| !t.is_branch()) {
            owners.push((scenes.clone(), t.block));
        }
    }
    let mut out: Vec<SeamlessStream> = Vec::new();
    for (scenes, block) in owners {
        crate::reach::visit_reach(&m, block, &mut |s| {
            let StmtKind::Goto {
                scene,
                seamless: Some(x),
            } = &s.kind
            else {
                return;
            };
            if x.fade.is_some() {
                return;
            }
            let to = m.scenes[m.scene_ix(*scene)].index();
            let tiles = scenes
                .iter()
                .map(|&from| slots.stream_tiles(m.scenes[from].index(), to))
                .max()
                .unwrap_or(0);
            if tiles == 0 {
                return;
            }
            // A goto reached through several trails is one statement,
            // warned for the most any of them streams.
            if let Some(o) = out
                .iter_mut()
                .find(|o| o.origin.file == s.origin.file && o.origin.span == s.origin.span)
            {
                if tiles > o.tiles {
                    o.tiles = tiles;
                    o.ticks = tiles.div_ceil(per_tick);
                }
                return;
            }
            out.push(SeamlessStream {
                scene: m.p.scenes[to].name.clone(),
                origin: s.origin,
                tiles,
                ticks: tiles.div_ceil(per_tick),
            });
        });
    }
    out.sort_by_key(|o| (o.origin.file.0, o.origin.span.start));
    Ok(out)
}
