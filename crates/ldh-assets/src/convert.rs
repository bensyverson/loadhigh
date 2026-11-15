//! The `dmg` target's converter: a plan's images and fonts converted by
//! gbcli's `assets` op through `gbcli serve`, which starts without a bundle
//! and answers it (07 ▸ How `ldh` talks to gbcli). The answer is gbcli's
//! own types, and the tile data its conversion keeps (`<kind>/<stem>.2bpp`
//! under `keep`), read back as plain bytes for the interpreter (07 ▸
//! Portability). The one module that calls gbcli for conversion (07 ▸ The
//! target seam).

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use gbcli_protocol::{AssetsArgs, BuildTarget, Op};
use ldh_gbcli::{HarnessError, Serve};
use ldh_interp::{Art, ConvertedImage};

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
    // Each answer is matched to its declaration by its label, which gbcli
    // derives from the manifest's name and refuses to repeat, never by
    // position: gbcli answers a manifest in its own order but a project's
    // fonts in name order (review rv102 F1).
    let mut images = by_label(made.images.images, |a| &a.label, "images")?;
    let mut fonts = by_label(made.images.fonts, |f| &f.label, "fonts")?;
    let mut art = Art::default();
    for (name, entry) in plan.images.iter().zip(&plan.manifest.images) {
        let stem = stem(&entry.image);
        let asset = take(&mut images, stem, "image")?;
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
    for (name, entry) in plan.fonts.iter().zip(&plan.manifest.fonts) {
        let font = take(&mut fonts, stem(&entry.font), "font")?;
        art.fonts.insert(name.clone(), font);
    }
    if let Some(label) = images.keys().chain(fonts.keys()).next() {
        return Err(AssetError::Mismatch(format!(
            "gbcli answered `{label}`, which the plan did not name"
        )));
    }
    Ok(art)
}

/// Each of gbcli's answers by its label; two of one label are a mismatch.
fn by_label<T>(
    answers: Vec<T>,
    label: impl Fn(&T) -> &String,
    what: &str,
) -> Result<BTreeMap<String, T>, AssetError> {
    let mut out = BTreeMap::new();
    for a in answers {
        let l = label(&a).clone();
        if out.insert(l.clone(), a).is_some() {
            return Err(AssetError::Mismatch(format!(
                "gbcli answered two {what} labeled `{l}`"
            )));
        }
    }
    Ok(out)
}

/// The answer for the manifest entry of file stem `stem`, by the label
/// gbcli gives it.
fn take<T>(answers: &mut BTreeMap<String, T>, stem: &str, what: &str) -> Result<T, AssetError> {
    let l = label(stem);
    answers.remove(&l).ok_or_else(|| {
        AssetError::Mismatch(format!(
            "gbcli converted no {what} labeled `{l}` (`{stem}`)"
        ))
    })
}

/// The labels' stem gbcli derives from a file stem (gbcli crates/build/src/
/// images/find.rs ▸ `stems`): its words between `_` and `-`, each with its
/// first letter upper-cased, joined (`hero_shot` is `HeroShot`).
fn label(stem: &str) -> String {
    stem.split(['_', '-'])
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut c = w.chars();
            c.next()
                .map(|f| f.to_ascii_uppercase())
                .into_iter()
                .chain(c)
                .collect::<String>()
        })
        .collect()
}

/// An image's or a font's file stem under `assets/`, as gbcli names its
/// data and labels (`sprites/hero.16x16.png` keeps `sprites/hero.2bpp`).
fn stem(image: &str) -> &str {
    let file = image.rsplit('/').next().unwrap_or(image);
    file.split('.').next().unwrap_or(file)
}
