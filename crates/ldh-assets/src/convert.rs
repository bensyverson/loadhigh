//! The `dmg` target's converter: a plan's images and fonts converted by
//! gbcli's `assets` op through `gbcli serve`, which starts without a bundle
//! and answers it (07 ▸ How `ldh` talks to gbcli). The answer is gbcli's
//! own types, and the tile data its conversion keeps (`<kind>/<stem>.2bpp`
//! under `keep`), read back as plain bytes for the interpreter (07 ▸
//! Portability). The one module that calls gbcli for conversion (07 ▸ The
//! target seam).

use std::fs;
use std::path::{Path, PathBuf};

use gbcli_protocol::{AssetsArgs, BuildTarget, Op};
use ldh_interp::{Art, ConvertedImage};
use ldh_oracle::gbcli::{HarnessError, Serve};

use crate::plan::Plan;

/// What stopped a conversion.
#[derive(Debug)]
pub enum AssetError {
    /// gbcli could not be started or talked to, or answered an error
    /// (gbcli's, passed through: an image it refused is `build_failed`).
    Gbcli(HarnessError),
    /// A file the conversion kept could not be read.
    Unreadable { path: PathBuf, why: String },
    /// gbcli answered with other images or fonts than the plan named.
    Mismatch(String),
}

/// `plan` converted by the gbcli at `binary`, working in `work`: its
/// session store (`work/.gbcli/`) and the data the conversion keeps
/// (`work/keep/`). An empty plan starts no gbcli.
pub fn convert(binary: &Path, plan: &Plan, work: &Path) -> Result<Art, AssetError> {
    if plan.is_empty() {
        return Ok(Art::default());
    }
    let keep = work.join("keep");
    let made_dir = |p: &Path| {
        fs::create_dir_all(p).map_err(|e| AssetError::Unreadable {
            path: p.to_owned(),
            why: e.to_string(),
        })
    };
    made_dir(&work.join(".gbcli"))?;
    made_dir(&keep)?;
    let mut serve = Serve::start(binary, work, None).map_err(AssetError::Gbcli)?;
    let body = serve
        .call(Op::Assets(AssetsArgs {
            dir: None,
            manifest: Some(plan.manifest.clone()),
            target: BuildTarget::default(),
            keep: Some(keep.display().to_string()),
            glyphs: Default::default(),
        }))
        .map_err(AssetError::Gbcli)?;
    let made = body
        .assets
        .ok_or_else(|| AssetError::Mismatch("`assets` answered no assets".into()))?;
    let images = made.images;
    if images.images.len() != plan.images.len() {
        return Err(AssetError::Mismatch(format!(
            "asked for {} images, gbcli converted {}",
            plan.images.len(),
            images.images.len()
        )));
    }
    let mut art = Art::default();
    // gbcli answers the images in the manifest's order.
    for ((name, asset), entry) in plan
        .images
        .iter()
        .zip(images.images)
        .zip(&plan.manifest.images)
    {
        let stem = stem(&entry.image);
        let path = keep.join(asset.kind.dir()).join(format!("{stem}.2bpp"));
        // A sheet whose every unit is transparent keeps no tile data.
        let data = match fs::read(&path) {
            Ok(d) => d,
            Err(_) if asset.tiles == 0 => Vec::new(),
            Err(e) => {
                return Err(AssetError::Unreadable {
                    path,
                    why: e.to_string(),
                });
            }
        };
        art.images
            .insert(name.clone(), ConvertedImage { asset, data });
    }
    // gbcli answers the fonts in the order of their names under assets/.
    let mut fonts: Vec<(&str, &String)> = plan
        .manifest
        .fonts
        .iter()
        .map(|f| f.font.as_str())
        .zip(&plan.fonts)
        .collect();
    fonts.sort();
    if fonts.len() != images.fonts.len() {
        return Err(AssetError::Mismatch(format!(
            "asked for {} fonts, gbcli read {}",
            fonts.len(),
            images.fonts.len()
        )));
    }
    for ((_, name), font) in fonts.into_iter().zip(images.fonts) {
        art.fonts.insert(name.clone(), font);
    }
    Ok(art)
}

/// An image's file stem under `assets/`, as gbcli names its data
/// (`sprites/hero.16x16.png` keeps `sprites/hero.2bpp`).
fn stem(image: &str) -> &str {
    let file = image.rsplit('/').next().unwrap_or(image);
    file.split('.').next().unwrap_or(file)
}
