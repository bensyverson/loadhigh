//! The plan converted without gbcli: ldh-art, fed the files' bytes. The
//! host half of the pure converter (a browser host passes uploaded bytes
//! to ldh-art directly); [`convert`](crate::convert) stays the converter
//! `ldh build` uses and the oracle this one is held to.

use std::fs;

use ldh_art::{FramePad, ImageIn, PaletteEntry, PaletteIn, Request};
use ldh_interp::Art;
use ldh_ir::ast::PaletteColor;

use crate::convert::AssetError;
use crate::plan::Plan;

/// `plan` converted by ldh-art, its images read from the files the plan
/// names. A game with a font is refused naming it: ldh-art converts images
/// and palettes only.
pub fn convert_pure(plan: &Plan) -> Result<Art, AssetError> {
    if let Some(font) = plan.manifest.fonts.first() {
        return Err(AssetError::Art(ldh_art::ArtError::Unsupported {
            file: font.file.clone(),
            feature: "a font (the pure converter reads images and palettes)".into(),
        }));
    }
    let mut images = Vec::with_capacity(plan.images.len());
    for (planned, entry) in plan.images.iter().zip(&plan.manifest.images) {
        let png = fs::read(&entry.file).map_err(|e| AssetError::Unreadable {
            path: entry.file.clone().into(),
            why: e.to_string(),
        })?;
        images.push(ImageIn {
            name: planned.name.clone(),
            stem: planned.stem.clone(),
            image: entry.image.clone(),
            file: entry.file.clone(),
            png,
            pad: planned.pad.map(|p| FramePad {
                width: p.width,
                height: p.height,
                padded: p.padded,
            }),
            resident: entry.resident,
            dmg: entry.dmg.clone(),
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
    ldh_art::convert(&Request {
        images,
        palettes,
        pins: plan.manifest.palettes.pins.clone(),
        objects: plan
            .manifest
            .objects
            .unwrap_or(gbcli_protocol::ObjectSize::Tall),
    })
    .map_err(AssetError::Art)
}
