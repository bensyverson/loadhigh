//! The conversion: a request's PNGs and palettes made the interpreter's
//! art, by gbcli's own rules (project/ ▸ the oracle is gbcli's `assets`
//! answer, which crates/ldh/tests/it/art_differential.rs compares).

use std::collections::BTreeMap;

use gbcli_protocol::{ImageAsset, ImageKind};
use ldh_interp::{Art, ConvertedImage};

use crate::error::ArtError;
use crate::fonts;
use crate::pad::pad;
use crate::raster::Raster;
use crate::read;
use crate::request::{ImageIn, Override, PaletteEntry, PaletteIn, Request};
use crate::shading::{Shading, project_colors};
use crate::sheet::{self, Cut};
use crate::tiles::{self, Parts, limit};

/// One image read: what its manifest name says it is, its pixels, and its
/// `dmg` override's when it has one.
struct Read<'a> {
    image: &'a ImageIn,
    kind: ImageKind,
    frame: Option<(u32, u32)>,
    raster: Raster,
    over: Option<(&'a Override, Raster)>,
}

/// The art of `request`: every image converted, and every palette's byte,
/// under one shade rule chosen over all the colors, and every font read.
pub fn convert(request: &Request) -> Result<Art, ArtError> {
    if request.images.is_empty() && request.palettes.is_empty() && request.fonts.is_empty() {
        return Ok(Art::default());
    }
    // gbcli reads the fonts before the images, so a font it refuses is the
    // error a game with a bad image too is told of.
    let mut fonts = Vec::with_capacity(request.fonts.len());
    for font in &request.fonts {
        fonts.push((font.name.clone(), fonts::convert(font)?));
    }
    let resolve = read::palettes(&request.palettes.iter().map(|p| &p.wire).collect::<Vec<_>>());
    let mut images: Vec<Read> = Vec::new();
    for image in &request.images {
        let (kind, frame) = kind_and_frame(image)?;
        let load = |file: &str, bytes: &[u8]| -> Result<Raster, ArtError> {
            let raster = read::read(file, bytes, &resolve)?;
            match (image.pad, kind) {
                (Some(p), ImageKind::Sprites) => {
                    pad(&raster, p).map_err(|why| ArtError::Unpadded {
                        file: file.to_owned(),
                        why,
                    })
                }
                _ => Ok(raster),
            }
        };
        let raster = load(&image.file, &image.bytes)?;
        let over = match &image.dmg {
            Some(o) => Some((o, load(&o.file, &o.bytes)?)),
            None => None,
        };
        images.push(Read {
            image,
            kind,
            frame,
            raster,
            over,
        });
    }
    // One color, one shade, in every image, overrides included; the DMG
    // draws an override, not the color sheet it replaces (which still shaped
    // the choice).
    let colors = project_colors(
        images
            .iter()
            .flat_map(|r| std::iter::once(&r.raster).chain(r.over.iter().map(|(_, o)| o))),
    );
    let drawn = project_colors(
        images
            .iter()
            .map(|r| r.over.as_ref().map_or(&r.raster, |(_, o)| o)),
    );
    let shading = Shading::choose(&colors)
        .drawing(&drawn)
        .pinned(&request.pins);
    let mut art = Art::default();
    art.fonts.extend(fonts);
    for Read {
        image,
        kind,
        frame,
        raster,
        over,
    } in &images
    {
        // What the DMG draws, and the file an error about it names.
        let (file, raster) = match over {
            Some((o, over)) => {
                overridden(&image.file, &o.file, *kind, raster, over)?;
                (&o.file, over)
            }
            None => (&image.file, raster),
        };
        let parts = match kind {
            ImageKind::Bg | ImageKind::Tiles => tiles::build(file, raster, &shading)?,
            ImageKind::Sprites => sheet::build(
                file,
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

/// The checks that make `over` (in `dmg`) a DMG version `color` (in
/// `file`) can stand beside (gbcli's `derive::override_size` and
/// `override_alpha`): the same size pixel for pixel; the color image's own
/// transparency (a background has none, a sheet's pixels are drawn or
/// not); and, for a sheet, clear exactly where the override is clear, since
/// one frame list serves both machines.
fn overridden(
    file: &str,
    dmg: &str,
    kind: ImageKind,
    color: &Raster,
    over: &Raster,
) -> Result<(), ArtError> {
    if (color.width, color.height) != (over.width, over.height) {
        return Err(limit(
            dmg,
            format!(
                "it is {}x{} pixels; as the DMG version of {file}, which is {}x{}, it must be \
                 the same size, pixel for pixel",
                over.width, over.height, color.width, color.height
            ),
        ));
    }
    let sheet = kind == ImageKind::Sprites;
    let bad = color
        .rgba
        .iter()
        .filter(|p| p[3] != 0xFF && !(sheet && p[3] == 0))
        .count();
    if bad > 0 {
        return Err(limit(
            file,
            format!(
                "it has {bad} pixel(s) that are not {}, beside its DMG version {dmg}",
                if sheet { "opaque or clear" } else { "opaque" }
            ),
        ));
    }
    if sheet {
        let differ = color
            .rgba
            .iter()
            .zip(&over.rgba)
            .filter(|(c, o)| (c[3] == 0) != (o[3] == 0))
            .count();
        if differ > 0 {
            return Err(limit(
                dmg,
                format!(
                    "{file} and its DMG version are transparent in different places ({differ} \
                     pixel(s)); one frame list serves both machines, so an object exists on \
                     both or on neither"
                ),
            ));
        }
    }
    Ok(())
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
pub(crate) fn label(stem: &str) -> String {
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
