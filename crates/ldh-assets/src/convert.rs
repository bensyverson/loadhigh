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

use gbcli_protocol::{AssetManifest, AssetsArgs, BuildTarget, ImageKind, Op, PixelsArgs};
use ldh_gbcli::{HarnessError, Serve};
use ldh_interp::{Art, ConvertedImage};

use crate::pad::pad_text;
use crate::plan::{Pad, Plan};
use crate::shade::{Unshaded, to_shades};
use crate::shade_table;

/// What stopped a conversion.
#[derive(Debug)]
pub enum AssetError {
    /// gbcli could not be started or talked to, or answered an error
    /// (gbcli's, passed through: an image it refused is `build_failed`).
    Gbcli(HarnessError),
    /// A file the conversion kept could not be read, or a padded sheet
    /// written.
    Unreadable { path: PathBuf, why: String },
    /// gbcli answered with other images or fonts than the plan named.
    Mismatch(String),
    /// A sheet's frames could not be padded to 8x16 objects (question
    /// 565): gbcli's pixel text of `path` was not a layout of rows the
    /// padding moves, or the sheet is not whole frames.
    Unpadded { path: String, why: String },
    /// A parted sprite's sheets could not be composed (09 ▸ Sprite
    /// parts): a sheet of the wrong size, or more parts than a slot's mask
    /// holds.
    Parts { sprite: String, why: String },
    /// A sprite sheet paints an opaque white pixel, which no color index
    /// shows under OBP `$E4`, index 0 being clear (question 886 (a)):
    /// `sheet` is the sprite's name, or `sprite.part` for a part's sheet,
    /// and `file` the image it was read from.
    OpaqueWhite { sheet: String, file: String },
    /// A song's file is not there: `path` is the one its `from` names, or
    /// the conventional `assets/song/NAME.uge` (songs.rs).
    SongMissing { song: String, path: String },
    /// A song without `from` has both conventional files, `.uge` and
    /// `.song`, and which one plays would be a guess.
    SongAmbiguous { song: String, paths: [String; 2] },
    /// gbcli read the song's file as neither a `.uge` nor song text: its
    /// message and remedy.
    SongUnreadable {
        song: String,
        path: String,
        why: String,
        remedy: String,
    },
    /// The pure converter refused an image (ldh-art's, naming the file and
    /// the feature): only [`convert_pure`](crate::convert_pure) gives it.
    Art(ldh_art::ArtError),
    /// The song asks to be ticked by the timer (`timer on`), and edition 1
    /// ticks hUGEDriver once a frame.
    SongTimer { song: String, path: String },
}

/// `plan` converted by the gbcli at `binary`, working in `work`: its
/// session store (`work/.gbcli/`), the data the conversion keeps
/// (`work/keep/`) and the padded sheets (`work/pad/`). An empty plan
/// starts no gbcli.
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
    // One request for the program: a parted sprite's sheets go in marked
    // stored (`resident: false`, the plan's), out of gbcli's count of the
    // object tiles loaded at once (question 784 (b)).
    let manifest = padded(&mut serve, plan, &work.join("pad"))?;
    let body = serve
        .call(Op::Assets(AssetsArgs {
            dir: None,
            manifest: Some(manifest),
            target: BuildTarget::default(),
            keep: Some(keep.display().to_string()),
            glyphs: Default::default(),
        }))
        .map_err(AssetError::Gbcli)?;
    let made = body
        .assets
        .ok_or_else(|| AssetError::Mismatch("`assets` answered no assets".into()))?;
    let shades = made.images.color_shades;
    let (made_images, made_fonts) = (made.images.images, made.images.fonts);
    // Each answer is matched to its declaration by its label, which gbcli
    // derives from the manifest's name and refuses to repeat, never by
    // position: gbcli answers a manifest in its own order but a project's
    // fonts in name order (review rv102 F1).
    let mut images = by_label(made_images, |a| &a.label, "images")?;
    let mut fonts = by_label(made_fonts, |f| &f.label, "fonts")?;
    let mut art = Art::default();
    for (planned, entry) in plan.images.iter().zip(&plan.manifest.images) {
        let (name, stem) = (&planned.name, planned.stem.as_str());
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
        let mut image = ConvertedImage { asset, data };
        // Both executors draw a sheet's index as its shade (question 886
        // (a)); a background's index already is its shade (BGP $E4).
        if image.asset.kind == ImageKind::Sprites {
            to_shades(&mut image).map_err(|e| match e {
                Unshaded::NoObp => AssetError::Mismatch(format!(
                    "gbcli answered no OBP for the sheet `{}`",
                    image.asset.label
                )),
                Unshaded::OpaqueWhite => AssetError::OpaqueWhite {
                    sheet: name.clone(),
                    file: entry.file.clone(),
                },
            })?;
        }
        art.images.insert(name.clone(), image);
    }
    for (name, entry) in plan.fonts.iter().zip(&plan.manifest.fonts) {
        let font = take(&mut fonts, stem(&entry.font), "font")?;
        art.fonts.insert(name.clone(), font);
    }
    // Each palette's byte, built from gbcli's per-color answer (the shade
    // table ▸ 3): a gray entry is its shade whatever the rule, and a hex
    // entry its color's, entry i in bits 2i and 2i+1 — so a palette's
    // grays keep their shades under any rule, which gbcli's own palette
    // byte does not promise. The answer is kept for the build's listing.
    let answered = shade_table::answered(&shades)?;
    for p in &plan.palettes {
        let byte = shade_table::byte_of(p, &answered)?;
        art.palettes.insert(p.name.clone(), byte);
    }
    art.shades = shades;
    if let Some(label) = images.keys().chain(fonts.keys()).next() {
        return Err(AssetError::Mismatch(format!(
            "gbcli answered `{label}`, which the plan did not name"
        )));
    }
    Ok(art)
}

/// `plan`'s manifest with each sheet whose frames need padding (question
/// 565) read from padded pixel text written under `dir`, its DMG sheet
/// too: gbcli writes the sheet's canonical text, [`pad_text`] pads it, and
/// gbcli reads the padded text by its content, as it reads a PNG.
fn padded(serve: &mut Serve, plan: &Plan, dir: &Path) -> Result<AssetManifest, AssetError> {
    let mut manifest = plan.manifest.clone();
    for (planned, entry) in plan.images.iter().zip(&mut manifest.images) {
        let Some(pad) = planned.pad else { continue };
        if !dir.exists() {
            fs::create_dir_all(dir).map_err(|e| AssetError::Unreadable {
                path: dir.to_owned(),
                why: e.to_string(),
            })?;
        }
        entry.file = pad_one(serve, &entry.file, pad, dir, &planned.stem)?;
        if let Some(dmg) = &entry.dmg {
            let base = format!("{}-dmg", planned.stem);
            entry.dmg = Some(pad_one(serve, dmg, pad, dir, &base)?);
        }
    }
    Ok(manifest)
}

/// The image `file` padded by `pad`, written as `dir/<base>.pixels`
/// (gbcli's canonical text of it beside, `<base>.canonical.pixels`); its
/// path.
fn pad_one(
    serve: &mut Serve,
    file: &str,
    pad: Pad,
    dir: &Path,
    base: &str,
) -> Result<String, AssetError> {
    let canonical = dir.join(format!("{base}.canonical.pixels"));
    serve
        .call(Op::Pixels(PixelsArgs {
            file: file.to_owned(),
            text: Some(canonical.display().to_string()),
            ..PixelsArgs::default()
        }))
        .map_err(AssetError::Gbcli)?;
    let text = fs::read_to_string(&canonical).map_err(|e| AssetError::Unreadable {
        path: canonical.clone(),
        why: e.to_string(),
    })?;
    let out = pad_text(&text, pad).map_err(|why| AssetError::Unpadded {
        path: file.to_owned(),
        why,
    })?;
    let path = dir.join(format!("{base}.pixels"));
    fs::write(&path, out).map_err(|e| AssetError::Unreadable {
        path: path.clone(),
        why: e.to_string(),
    })?;
    Ok(path.display().to_string())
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
