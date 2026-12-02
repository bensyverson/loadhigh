//! A sprite sheet of 8x16 (or 8x8) objects on the DMG (gbcli's
//! `sheet::check` and `encode`, then ldh-assets' shade rewrite): three
//! shades plus transparent, ten objects a line, forty in all, whole objects
//! deduplicated with flips, frames in reading order.
//!
//! gbcli numbers a sheet's opaque shades by the shades it uses and answers
//! that order as the sheet's OBP; ldh then rewrites every index to the
//! shade the OBP gives it, so both executors draw through OBP `$E4`. This
//! module goes straight to that result: a pixel's value is its shade, 0 for
//! a clear one, and the OBP is `$E4`.

use std::collections::{BTreeSet, HashMap};

use gbcli_protocol::{Flip, ObjectSize, TileEntry};

use crate::error::ArtError;
use crate::raster::Raster;
use crate::shading::Shading;
use crate::tiles::{BANK_BYTES, Parts, encode, limit, size};

/// Objects one line shows, and OAM holds (Pan Docs, OAM).
const PER_LINE: usize = 10;
const TOTAL: usize = 40;
/// Tiles objects address ($8000-$8FFF).
const OBJ_TILES: usize = 256;
/// Opaque shades in an object palette.
const OBJ_SHADES: usize = 3;
/// Pixels a frame spans at most each way: OAM positions are bytes.
const FRAME_SPAN: u32 = 256;

/// The OBP that shows each index as its own shade.
const IDENTITY_OBP: u8 = 0xE4;

/// How a sheet is cut: its frame size (the file name's, else the whole
/// sheet), its object size, and whether it loads whole.
pub struct Cut {
    pub frame: Option<(u32, u32)>,
    pub object: ObjectSize,
    pub resident: bool,
}

/// The sheet `pixels` is, cut as `cut` says; `name` is the declaration the
/// refusal for an opaque white pixel names.
pub fn build(
    file: &str,
    name: &str,
    pixels: &Raster,
    cut: &Cut,
    shading: &Shading,
) -> Result<Parts, ArtError> {
    let object = cut.object;
    let oh = object.height();
    if let Some(e) = size(file, pixels, oh) {
        return Err(e);
    }
    let (fw, fh) = cut.frame.unwrap_or((pixels.width, pixels.height));
    frame_shape(file, pixels, cut.frame.is_some(), (fw, fh), oh)?;
    // The shades each pixel falls to, None where it is clear.
    let bad_alpha = pixels
        .rgba
        .iter()
        .filter(|p| p[3] != 0 && p[3] != 0xFF)
        .count();
    if bad_alpha > 0 {
        return Err(limit(
            file,
            format!(
                "it has {bad_alpha} partly transparent pixel(s); an object's pixel is drawn or not"
            ),
        ));
    }
    let shade_at = |x: u32, y: u32| -> u8 {
        let p = pixels.at(x, y);
        if p[3] == 0 { 0 } else { shading.shade(p) }
    };
    let used: BTreeSet<u8> = pixels
        .rgba
        .iter()
        .filter(|p| p[3] != 0)
        .map(|&p| shading.shade(p))
        .collect();
    if used.len() > OBJ_SHADES {
        return Err(limit(
            file,
            format!(
                "its colors fall to all 4 shades; an object palette has 3 shades plus \
                 transparent ({OBJ_SHADES} shades at most)"
            ),
        ));
    }
    // A unit's pixels: 8 a row, `oh` rows, each its shade or 0.
    let unit = |ux: u32, uy: u32| -> Vec<u8> {
        (0..8 * oh)
            .map(|i| shade_at(ux + i % 8, uy + i / 8))
            .collect()
    };
    let columns = (pixels.width / 8) as usize;
    let mut kept: Vec<Vec<u8>> = Vec::new();
    let mut known: HashMap<Vec<u8>, (usize, Flip)> = HashMap::new();
    let mut units: Vec<Option<(usize, Flip)>> = vec![None; columns * (pixels.height / oh) as usize];
    let mut frames = 0usize;
    // The most objects on one line of a frame, and in one frame.
    let (mut worst_line, mut worst_total) = (0usize, 0usize);
    let mut lists = 0usize;
    for fy in (0..pixels.height).step_by(fh as usize) {
        for fx in (0..pixels.width).step_by(fw as usize) {
            let mut placed = 0usize;
            for oy in (0..fh).step_by(oh as usize) {
                let mut line = 0usize;
                for ox in (0..fw).step_by(8) {
                    let (ux, uy) = (fx + ox, fy + oy);
                    let data = unit(ux, uy);
                    if data.iter().all(|&s| s == 0) {
                        continue;
                    }
                    let (k, flip) = match known.get(&data) {
                        Some(&found) => found,
                        None => {
                            kept.push(data.clone());
                            let k = kept.len() - 1;
                            known.entry(data.clone()).or_insert((k, Flip::None));
                            // The new unit's mirrored variants, which an
                            // earlier unit's entry wins over.
                            for (f, variant) in flips(&data) {
                                known.entry(variant).or_insert((k, f));
                            }
                            (k, Flip::None)
                        }
                    };
                    units[(uy / oh) as usize * columns + (ux / 8) as usize] = Some((k, flip));
                    placed += 1;
                    line += 1;
                }
                worst_line = worst_line.max(line);
            }
            worst_total = worst_total.max(placed);
            lists += 1 + 4 * placed;
            frames += 1;
        }
    }
    let ext_hint = "name the frame size, e.g. sprite.16x16.png";
    if worst_line > PER_LINE {
        return Err(limit(
            file,
            format!(
                "a {fw}x{fh} frame puts {worst_line} objects side by side; a line shows \
                 {PER_LINE}, and the rest don't draw ({ext_hint})"
            ),
        ));
    }
    if worst_total > TOTAL {
        return Err(limit(
            file,
            format!(
                "a {fw}x{fh} frame needs {worst_total} objects; OAM holds {TOTAL} ({ext_hint})"
            ),
        ));
    }
    let per = object.tiles() as usize;
    if cut.resident && kept.len() * per > OBJ_TILES {
        return Err(limit(
            file,
            format!(
                "it needs {} tiles ({} unique objects); objects address {OBJ_TILES}",
                kept.len() * per,
                kept.len()
            ),
        ));
    }
    let bytes = kept.len() * 16 * per + frames * 2 + lists;
    if bytes > BANK_BYTES {
        return Err(limit(
            file,
            format!(
                "its section ({} units of {} bytes, and {frames} frames' pointers and object \
                 lists) is {bytes} bytes; a bank holds {BANK_BYTES}",
                kept.len(),
                16 * per
            ),
        ));
    }
    // A shade 0 that is opaque has no index under OBP $E4: index 0 is clear.
    if used.contains(&0) {
        return Err(ArtError::OpaqueWhite {
            sheet: name.to_owned(),
            file: file.to_owned(),
        });
    }
    Ok(Parts {
        width: pixels.width / 8,
        height: pixels.height / 8,
        tiles: (kept.len() * per) as u32,
        frames: Some(frames as u32),
        objects: Some(worst_total as u32),
        object_size: Some(object),
        obp: Some(IDENTITY_OBP),
        tile_map: units
            .iter()
            .map(|u| {
                u.map(|(k, flip)| TileEntry {
                    index: (k * per) as u32,
                    flip,
                    palette: None,
                })
            })
            .collect(),
        data: kept.iter().flat_map(|u| encode(u)).collect(),
    })
}

/// The problem with the sheet's frames, if any: whole objects, a grid that
/// tiles the sheet, and a span OAM can place (gbcli's `frame_shape`).
fn frame_shape(
    file: &str,
    pixels: &Raster,
    named: bool,
    (fw, fh): (u32, u32),
    oh: u32,
) -> Result<(), ArtError> {
    let (w, h) = (pixels.width, pixels.height);
    let shape = format!("its frames are {fw}x{fh}");
    if fw == 0 || fw % 8 != 0 {
        return Err(limit(
            file,
            format!("{shape}; a frame is whole objects, so its width is a multiple of 8"),
        ));
    }
    if fh == 0 || fh % oh != 0 {
        return Err(limit(
            file,
            format!("{shape}; a frame is whole objects, so its height is a multiple of {oh}"),
        ));
    }
    if w % fw != 0 || h % fh != 0 {
        return Err(limit(
            file,
            format!(
                "{shape}, which don't tile the {w}x{h} sheet; frames run left to right, then \
                 down, so its width and height are whole frames"
            ),
        ));
    }
    if fw > FRAME_SPAN || fh > FRAME_SPAN {
        let hint = if named {
            "name a smaller frame size"
        } else {
            "if the sheet holds several frames, name their size"
        };
        return Err(limit(
            file,
            format!(
                "{shape}; OAM positions are bytes, so one frame's objects span at most \
                 {FRAME_SPAN} pixels each way ({hint})"
            ),
        ));
    }
    Ok(())
}

/// A unit's flipped variants, as the hardware flips a whole object (8
/// pixels a row, as many rows as `data` holds).
fn flips(data: &[u8]) -> [(Flip, Vec<u8>); 3] {
    let bottom = (data.len() / 8).saturating_sub(1);
    let at = |flip: Flip| -> Vec<u8> {
        (0..data.len())
            .map(|i| {
                let (x, y) = (i % 8, i / 8);
                let x = if flip.x() { 7 - x } else { x };
                let y = if flip.y() { bottom - y } else { y };
                data[y * 8 + x]
            })
            .collect()
    };
    [Flip::X, Flip::Y, Flip::Xy].map(|f| (f, at(f)))
}
