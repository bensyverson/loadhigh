//! The size of each tileset's strip as its PNG draws it (09 ▸ Tileset: a
//! strip of kinds a map's cell wide), read from the file's header alone so
//! D-TILES-STRIP-SIZE needs no gbcli. A file that is absent or no PNG is
//! left out: gbcli's own message about it stands.

use std::fs::File;
use std::io::Read;
use std::path::Path;

use ldh_ir::ast::{AssetData, AssetKind, Program};
use ldh_ir::lir::StripSize;

use crate::plan::plan;

/// The eight bytes every PNG starts with.
const SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

/// Each `tiles` declaration of `program`, a game in folder `root`, whose
/// file is a PNG, with the size in pixels its header gives; an `animtiles`
/// has no strip of its own.
pub fn strip_sizes(program: &Program, root: &Path) -> Vec<StripSize> {
    let plan = plan(program, root);
    plan.images
        .iter()
        .zip(&plan.manifest.images)
        .filter(|(planned, _)| {
            program.assets.iter().any(|a| {
                a.name == planned.name
                    && a.kind == AssetKind::Tiles
                    && !matches!(a.data, AssetData::AnimTiles(_))
            })
        })
        .filter_map(|(planned, image)| {
            let file = Path::new(&image.file);
            let (width, height) = png_size(file)?;
            Some(StripSize {
                name: planned.name.clone(),
                file: file
                    .strip_prefix(root)
                    .unwrap_or(file)
                    .display()
                    .to_string(),
                width,
                height,
            })
        })
        .collect()
}

/// A PNG's width and height in pixels, from its header chunk.
fn png_size(file: &Path) -> Option<(u32, u32)> {
    let mut head = [0u8; 24];
    File::open(file).ok()?.read_exact(&mut head).ok()?;
    (head[..8] == SIGNATURE && &head[12..16] == b"IHDR").then_some(())?;
    let side = |at: usize| u32::from_be_bytes([head[at], head[at + 1], head[at + 2], head[at + 3]]);
    Some((side(16), side(20)))
}
