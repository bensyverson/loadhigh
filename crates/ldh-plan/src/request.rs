//! A plan made the pure converter's request: the plan's declarations
//! beside the bytes of each file it names, read by the host.

use std::fmt;

use gbcli_protocol::ObjectSize;
use ldh_art::{ArtError, FontIn, FramePad, ImageIn, Override, PaletteEntry, PaletteIn, Request};
use ldh_ir::ast::PaletteColor;

use crate::plan::Plan;

/// Why a request could not be made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RequestError {
    /// A file the plan names, which the host could not read.
    Unread { file: String, why: String },
    /// A game the converter does not handle. Kept for hosts that match on
    /// it; the request itself no longer refuses anything.
    Art(ArtError),
}

impl fmt::Display for RequestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RequestError::Unread { file, why } => write!(f, "{file}: {why}"),
            RequestError::Art(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for RequestError {}

/// The request for `plan`, each image's bytes (and its `dmg` sheet's) from
/// `read`, which is handed the file as the plan names it; so is each font's.
pub fn request(
    plan: &Plan,
    mut read: impl FnMut(&str) -> Result<Vec<u8>, String>,
) -> Result<Request, RequestError> {
    let mut load = |file: &str| {
        read(file).map_err(|why| RequestError::Unread {
            file: file.to_owned(),
            why,
        })
    };
    let mut images = Vec::with_capacity(plan.images.len());
    for (planned, entry) in plan.images.iter().zip(&plan.manifest.images) {
        let bytes = load(&entry.file)?;
        let dmg = match &entry.dmg {
            Some(file) => Some(Override {
                file: file.clone(),
                bytes: load(file)?,
            }),
            None => None,
        };
        images.push(ImageIn {
            name: planned.name.clone(),
            stem: planned.stem.clone(),
            image: entry.image.clone(),
            file: entry.file.clone(),
            bytes,
            pad: planned.pad.map(|p| FramePad {
                width: p.width,
                height: p.height,
                padded: p.padded,
            }),
            resident: entry.resident,
            dmg,
        });
    }
    let mut fonts = Vec::with_capacity(plan.fonts.len());
    for (name, entry) in plan.fonts.iter().zip(&plan.manifest.fonts) {
        fonts.push(FontIn {
            name: name.clone(),
            font: entry.font.clone(),
            file: entry.file.clone(),
            bytes: load(&entry.file)?,
        });
    }
    let palettes = plan
        .palettes
        .iter()
        .zip(&plan.manifest.palettes.palettes)
        .map(|(planned, wire)| PaletteIn {
            name: planned.name.clone(),
            wire: wire.clone(),
            entries: planned.colors.map(|c| match c {
                PaletteColor::Gray(s) => PaletteEntry::Gray(s),
                PaletteColor::Rgb(rgb) => PaletteEntry::Rgb(rgb),
            }),
        })
        .collect();
    Ok(Request {
        images,
        fonts,
        palettes,
        pins: plan.manifest.palettes.pins.clone(),
        objects: plan.manifest.objects.unwrap_or(ObjectSize::Tall),
    })
}
