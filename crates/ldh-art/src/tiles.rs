//! Tilesets and backgrounds (gbcli's `bg::check` and `encode`): the 8x8
//! tiles an image holds, deduplicated in order of first use, each as 2bpp
//! tile data, and one map entry a tile of the image. A tileset is a
//! background whose map the program builds itself from that entry list.

use std::collections::HashMap;

use gbcli_protocol::{Flip, ObjectSize, TileEntry};

use crate::error::ArtError;
use crate::raster::Raster;
use crate::shading::Shading;

/// Tiles one map addresses.
const MAP_TILES: usize = 256;

/// One ROMX bank: each image is one section, and a section lives in one
/// bank.
pub const BANK_BYTES: usize = 0x4000;

/// What a converted image holds, which `ImageAsset` and the tile data
/// carry.
pub struct Parts {
    pub width: u32,
    pub height: u32,
    pub tiles: u32,
    pub frames: Option<u32>,
    pub objects: Option<u32>,
    pub object_size: Option<ObjectSize>,
    pub obp: Option<u8>,
    pub tile_map: Vec<Option<TileEntry>>,
    pub data: Vec<u8>,
}

/// Color indices, 8 a row, as 2bpp: each row's low plane, then its high.
pub fn encode(indices: &[u8]) -> Vec<u8> {
    indices
        .chunks(8)
        .flat_map(|row| {
            let plane = |bit: u8| {
                row.iter()
                    .enumerate()
                    .fold(0u8, |b, (x, &i)| b | (((i >> bit) & 1) << (7 - x)))
            };
            [plane(0), plane(1)]
        })
        .collect()
}

pub fn limit(file: &str, why: String) -> ArtError {
    ArtError::Limit {
        file: file.to_owned(),
        why,
    }
}

/// The problem when `pixels` is not whole `row`-high rows of whole tiles
/// (gbcli's `census::size`).
pub fn size(file: &str, pixels: &Raster, row: u32) -> Option<ArtError> {
    let (w, h) = (pixels.width, pixels.height);
    if w % 8 != 0 || h % 8 != 0 || w == 0 || h == 0 {
        return Some(limit(
            file,
            format!("it is {w}x{h} pixels; tiles are 8x8, so both must be multiples of 8"),
        ));
    }
    if h % row != 0 {
        return Some(limit(
            file,
            format!(
                "it is {h} pixels high; 8x16 objects pair two tiles top over bottom, so a \
                 sheet's height is a multiple of 16"
            ),
        ));
    }
    None
}

/// The background or tileset `pixels` is, its colors shaded by `shading`.
pub fn build(file: &str, pixels: &Raster, shading: &Shading) -> Result<Parts, ArtError> {
    if let Some(e) = size(file, pixels, 8) {
        return Err(e);
    }
    let not_opaque = pixels.rgba.iter().filter(|p| p[3] != 0xFF).count();
    if not_opaque > 0 {
        return Err(limit(
            file,
            format!(
                "it has {not_opaque} pixel(s) that aren't opaque; the background has no \
                 transparency, so color 0 would draw there"
            ),
        ));
    }
    let (width, height) = (pixels.width / 8, pixels.height / 8);
    let mut number: HashMap<Vec<u8>, usize> = HashMap::new();
    let mut order: Vec<Vec<u8>> = Vec::new();
    let mut cells = Vec::with_capacity((width * height) as usize);
    for ty in 0..height {
        for tx in 0..width {
            let tile: Vec<u8> = (0..64)
                .map(|i| shading.shade(pixels.at(tx * 8 + i % 8, ty * 8 + i / 8)))
                .collect();
            let next = order.len();
            let n = *number.entry(tile.clone()).or_insert_with(|| {
                order.push(tile);
                next
            });
            cells.push(n);
        }
    }
    let unique = order.len();
    if unique > MAP_TILES {
        return Err(limit(
            file,
            format!("it needs {unique} unique tiles; one map addresses {MAP_TILES}"),
        ));
    }
    let map = (width * height) as usize;
    let rom = unique * 16 + map;
    if rom > BANK_BYTES {
        return Err(limit(
            file,
            format!(
                "its section ({unique} tiles of 16 bytes and a map of {map}) is {rom} bytes; a \
                 bank holds {BANK_BYTES}"
            ),
        ));
    }
    Ok(Parts {
        width,
        height,
        tiles: unique as u32,
        frames: None,
        objects: None,
        object_size: None,
        obp: None,
        tile_map: cells
            .iter()
            .map(|&u| {
                Some(TileEntry {
                    index: u as u32,
                    flip: Flip::None,
                    palette: None,
                })
            })
            .collect(),
        data: order.iter().flat_map(|t| encode(t)).collect(),
    })
}
