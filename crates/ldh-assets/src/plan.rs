//! A game's asset declarations resolved to files, as the manifest gbcli's
//! `assets` op converts (09 ▸ Shared types across the seam): each `sprite`
//! and `tiles` an image named as a project would hold it under `assets/`
//! (`sprites/hero.16x16.png`, which sets a sheet's frame size; `tiles/
//! level.png`), each `fixed` font a font. A declaration without `from`
//! reads `assets/<kind>/<name>.png` (09 ▸ How the language references
//! assets). Paths resolve against the game's folder.
//!
//! The declarations are read from the typed AST alone (rulings ▸
//! Eighty-eighth round 14, question 541): its path, a sprite's size and
//! target sheets, a font's width, and which `tiles` handle is an
//! `animtiles` (no image of its own). A picture and a `variable` font are
//! out of this leaf's scope and left out.

use std::path::Path;

use gbcli_protocol::{AssetManifest, ManifestFont, ManifestImage};
use ldh_ir::ast::{AssetData, AssetDecl, AssetKind, FontWidth, Program};

/// The manifest, and which declaration each of its entries is.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Plan {
    pub manifest: AssetManifest,
    /// Each manifest image's declaration name, in the manifest's order.
    pub images: Vec<String>,
    /// Each manifest font's declaration name, in the manifest's order.
    pub fonts: Vec<String>,
}

impl Plan {
    /// Whether there is nothing to convert.
    pub fn is_empty(&self) -> bool {
        self.images.is_empty() && self.fonts.is_empty()
    }
}

/// The plan for `program`'s declarations, a game in folder `root`, in
/// declaration order (the typed AST lists them by name).
pub fn plan(program: &Program, root: &Path) -> Plan {
    let mut assets: Vec<&AssetDecl> = program.assets.iter().collect();
    assets.sort_by_key(|a| (a.origin.file, a.origin.span.start));
    let mut plan = Plan::default();
    for a in assets {
        let name = &a.name;
        let file_of = |dir: &str, ext: &str| {
            let rel = a
                .path
                .clone()
                .unwrap_or_else(|| format!("assets/{dir}/{name}.{ext}"));
            root.join(rel).display().to_string()
        };
        match (a.kind, &a.data) {
            (AssetKind::Sprite, AssetData::Sprite { size, sheets, .. }) => {
                let dmg = sheets.iter().find(|s| s.target == "dmg");
                plan.manifest.images.push(ManifestImage {
                    image: format!("sprites/{name}.{}x{}.png", size.width, size.height),
                    file: file_of("sprites", "png"),
                    dmg: dmg.map(|d| root.join(&d.path).display().to_string()),
                });
                plan.images.push(name.clone());
            }
            (AssetKind::Tiles, AssetData::AnimTiles(_)) => {}
            (AssetKind::Tiles, _) => {
                plan.manifest.images.push(ManifestImage {
                    image: format!("tiles/{name}.png"),
                    file: file_of("tiles", "png"),
                    dmg: None,
                });
                plan.images.push(name.clone());
            }
            (
                AssetKind::Font,
                AssetData::Font {
                    width: FontWidth::Fixed,
                },
            ) => {
                plan.manifest.fonts.push(ManifestFont {
                    font: format!("fonts/{name}.yaff"),
                    file: file_of("fonts", "yaff"),
                });
                plan.fonts.push(name.clone());
            }
            _ => {}
        }
    }
    plan
}
