//! The conversion: a request's PNGs and palettes made the interpreter's
//! art, by gbcli's own rules (project/ ▸ the oracle is gbcli's `assets`
//! answer, which crates/ldh/tests/it/art_differential.rs compares).

use std::collections::BTreeMap;

use gbcli_protocol::{ImageAsset, ImageKind};
use ldh_interp::{Art, ConvertedImage};

use crate::error::ArtError;
use crate::pad::pad;
use crate::png::{self, PngError};
use crate::raster::Raster;
use crate::request::{ImageIn, PaletteEntry, PaletteIn, Request};
use crate::shading::{Shading, project_colors};
use crate::sheet::{self, Cut};
use crate::tiles::{self, Parts, limit};

/// One image decoded: what its manifest name says it is, and its pixels.
struct Read<'a> {
    image: &'a ImageIn,
    kind: ImageKind,
    frame: Option<(u32, u32)>,
    raster: Raster,
}

/// The art of `request`: every image converted, and every palette's byte,
/// under one shade rule chosen over all the colors. Fonts are not here (a
/// host that has them refuses the game, naming the font).
pub fn convert(request: &Request) -> Result<Art, ArtError> {
    if request.images.is_empty() && request.palettes.is_empty() {
        return Ok(Art::default());
    }
    let mut read: Vec<Read> = Vec::new();
    for image in &request.images {
        if let Some(dmg) = &image.dmg {
            return Err(ArtError::Unsupported {
                file: dmg.clone(),
                feature: "a `dmg` override sheet".into(),
            });
        }
        let (kind, frame) = kind_and_frame(image)?;
        // gbcli reads pixel text by its content, a byte-order mark allowed.
        let text = image
            .png
            .strip_prefix("\u{FEFF}".as_bytes())
            .unwrap_or(&image.png);
        if text.starts_with(b"format ") {
            return Err(ArtError::Unsupported {
                file: image.file.clone(),
                feature: "gbcli pixel text (a .pixels file); only PNG is read".into(),
            });
        }
        let mut raster = png::decode(&image.png).map_err(|e| match e {
            PngError::Unsupported(feature) => ArtError::Unsupported {
                file: image.file.clone(),
                feature,
            },
            PngError::Corrupt(why) => ArtError::Undecodable {
                file: image.file.clone(),
                why,
            },
        })?;
        if let (Some(p), ImageKind::Sprites) = (image.pad, kind) {
            raster = pad(&raster, p).map_err(|why| ArtError::Unpadded {
                file: image.file.clone(),
                why,
            })?;
        }
        read.push(Read {
            image,
            kind,
            frame,
            raster,
        });
    }
    let colors = project_colors(read.iter().map(|r| &r.raster));
    let shading = Shading::choose(&colors).pinned(&request.pins);
    let mut art = Art::default();
    for Read {
        image,
        kind,
        frame,
        raster,
    } in &read
    {
        let parts = match kind {
            ImageKind::Bg | ImageKind::Tiles => tiles::build(&image.file, raster, &shading)?,
            ImageKind::Sprites => sheet::build(
                &image.file,
                &image.name,
                raster,
                &Cut {
                    frame: *frame,
                    object: request.objects,
                    resident: image.resident,
                },
                &shading,
            )?,
        };
        art.images
            .insert(image.name.clone(), made(image, *kind, parts));
    }
    let shades = shading.color_shades(
        &request
            .palettes
            .iter()
            .map(|p| p.wire.clone())
            .collect::<Vec<_>>(),
    );
    let answered: BTreeMap<_, _> = shades.iter().map(|s| (s.color, s.shade)).collect();
    for p in &request.palettes {
        art.palettes
            .insert(p.name.clone(), palette_byte(p, &answered)?);
    }
    art.shades = shades;
    Ok(art)
}

/// The kind a manifest image's directory gives, and a sheet's frame size
/// from its `stem.WxH.png` name.
fn kind_and_frame(image: &ImageIn) -> Result<(ImageKind, Option<(u32, u32)>), ArtError> {
    let (dir, file) = image.image.split_once('/').unwrap_or(("", &image.image));
    let kind = match dir {
        "bg" => ImageKind::Bg,
        "sprites" => ImageKind::Sprites,
        "tiles" => ImageKind::Tiles,
        other => {
            return Err(ArtError::Unsupported {
                file: image.file.clone(),
                feature: format!("an image under `{other}/` (only bg, sprites and tiles)"),
            });
        }
    };
    if kind != ImageKind::Sprites {
        return Ok((kind, None));
    }
    let name = file.rsplit_once('.').map_or(file, |(name, _)| name);
    let Some((_, size)) = name.split_once('.') else {
        return Ok((kind, None));
    };
    let word = size.split_once('x').and_then(|(w, h)| {
        let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
        (digits(w) && digits(h)).then(|| Some((w.parse().ok()?, h.parse().ok()?)))?
    });
    match word {
        Some(frame) => Ok((kind, Some(frame))),
        None => Err(limit(
            &image.file,
            format!("`{size}` in its name is no frame size; name it stem.WxH.png, e.g. 16x16"),
        )),
    }
}

/// The interpreter's image of `parts`, with gbcli's labels.
fn made(image: &ImageIn, kind: ImageKind, parts: Parts) -> ConvertedImage {
    ConvertedImage {
        asset: ImageAsset {
            kind,
            source: image.image.clone(),
            label: label(&image.stem),
            width: parts.width,
            height: parts.height,
            tiles: parts.tiles,
            frames: parts.frames,
            objects: parts.objects,
            object_size: parts.object_size,
            obp: parts.obp,
            preview: String::new(),
            tile_map: parts.tile_map,
            gbc: None,
        },
        data: parts.data,
    }
}

/// The labels' stem gbcli derives from a file stem: its words between `_`
/// and `-`, each with its first letter upper-cased, joined (`hero_shot` is
/// `HeroShot`).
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

/// One palette's BGP byte, entry i's shade in bits 2i and 2i+1 (09 ▸
/// Palettes): a gray entry is its shade, and a color entry its color's
/// shade under the project's rule.
fn palette_byte(
    palette: &PaletteIn,
    answered: &BTreeMap<gbcli_protocol::Rgb555, u8>,
) -> Result<u8, ArtError> {
    let mut byte = 0;
    for (i, entry) in palette.entries.iter().enumerate() {
        let shade = match *entry {
            PaletteEntry::Gray(s) => s.min(3),
            PaletteEntry::Rgb([r, g, b]) => *answered
                .get(&gbcli_protocol::Rgb555::from_rgb888(r, g, b))
                .ok_or_else(|| ArtError::Unsupported {
                    file: format!("palette `{}`", palette.name),
                    feature: "a palette color the shade rule has no answer for".into(),
                })?,
        };
        byte |= shade << (2 * i);
    }
    Ok(byte)
}
