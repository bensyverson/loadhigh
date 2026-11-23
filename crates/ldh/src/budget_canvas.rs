//! What `ldh budget` says of a canvas (06 ▸ What `ldh budget` says of a
//! canvas, Revision 1545): per scene that names one, its canvases' tiles
//! and the video-memory tile each starts at, against the 256 the
//! background addresses; and the save record's bytes with each `saved`
//! canvas's. A canvas's RAM is the WRAM report's (`wCanvas_<name>`,
//! `wCanvasDirty_<name>`). Read from the lowered program: the slots are
//! ldh-lower's (canvases.rs), the record ldh-ir's `sav::Layout`.

use ldh_ir::lir::{self, VarSeg};
use serde::Serialize;

use crate::measure::thousands;

/// The canvases' figures, None for a program with none.
#[derive(Serialize)]
pub(crate) struct CanvasBudget {
    scenes: Vec<SceneTiles>,
    #[serde(skip_serializing_if = "Option::is_none")]
    save: Option<CanvasSave>,
}

#[derive(Serialize)]
struct SceneTiles {
    scene: String,
    tiles: u32,
    canvases: Vec<CanvasTiles>,
}

#[derive(Serialize)]
struct CanvasTiles {
    canvas: String,
    tiles: u16,
    first_tile: u16,
}

/// The save record of a program with a `saved` canvas: a save's bytes
/// (the records and the end tag), a slot's, the slots, and each canvas's
/// record value.
#[derive(Serialize)]
struct CanvasSave {
    used: u16,
    stride: u16,
    slots: u8,
    canvases: Vec<CanvasBytes>,
}

#[derive(Serialize)]
struct CanvasBytes {
    canvas: String,
    bytes: u16,
}

impl CanvasBudget {
    pub(crate) fn of(p: &lir::Program) -> Option<CanvasBudget> {
        if p.canvases.is_empty() {
            return None;
        }
        let scenes = (p.scenes.iter().enumerate())
            .filter_map(|(s, scene)| {
                let canvases: Vec<CanvasTiles> = (p.canvases.iter())
                    .filter(|c| c.named_by.contains(&s))
                    .map(|c| CanvasTiles {
                        canvas: c.name.clone(),
                        tiles: c.tiles(),
                        first_tile: c.first_tile,
                    })
                    .collect();
                (!canvases.is_empty()).then(|| SceneTiles {
                    scene: scene.name.clone(),
                    tiles: canvases.iter().map(|c| u32::from(c.tiles)).sum(),
                    canvases,
                })
            })
            .collect();
        let save = p.saves.as_ref().and_then(|s| {
            let canvases: Vec<CanvasBytes> = (s.vars.iter())
                .filter_map(|v| match v.segs.as_slice() {
                    [VarSeg::Canvas { handle, len }] => Some(CanvasBytes {
                        canvas: p.canvases.get(usize::from(*handle))?.name.clone(),
                        bytes: *len,
                    }),
                    _ => None,
                })
                .collect();
            let lens: Vec<u16> = s.vars.iter().map(|v| v.bytes).collect();
            (!canvases.is_empty()).then(|| CanvasSave {
                used: ldh_ir::sav::Layout::used(&lens).unwrap_or(u16::MAX),
                stride: s.stride,
                slots: s.slots,
                canvases,
            })
        });
        Some(CanvasBudget { scenes, save })
    }

    /// The text report's lines.
    pub(crate) fn text(&self, out: &mut String) {
        let n = |v: u64| thousands(v);
        out.push_str("canvas tiles by scene, of the 256 the background addresses:\n");
        for s in &self.scenes {
            let each: Vec<String> = (s.canvases.iter())
                .map(|c| format!("{} {} from tile {}", c.canvas, c.tiles, c.first_tile))
                .collect();
            out.push_str(&format!(
                "  scene {}: {} ({})\n",
                s.scene,
                n(u64::from(s.tiles)),
                each.join(", ")
            ));
        }
        if let Some(s) = &self.save {
            let each: Vec<String> = (s.canvases.iter())
                .map(|c| format!("{} {}", c.canvas, n(u64::from(c.bytes))))
                .collect();
            let total: u64 = s.canvases.iter().map(|c| u64::from(c.bytes)).sum();
            out.push_str(&format!(
                "save record: {} of a slot's {} bytes in {} slots, its canvases {} ({})\n",
                n(u64::from(s.used)),
                n(u64::from(s.stride)),
                s.slots,
                n(total),
                each.join(", ")
            ));
        }
    }
}
