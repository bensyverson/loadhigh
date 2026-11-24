//! The art the framebuffer draws, as a host hands it in (07 ▸ Portability:
//! the core does no I/O). The conversion is gbcli's `assets` op, which
//! ldh-assets calls; what comes back is gbcli's own types and the tile
//! data the conversion kept, so nothing here twins a gbcli wire type (07 ▸
//! Shared types).

use std::collections::BTreeMap;

use gbcli_protocol::{ColorShade, Flip, FontAsset, ImageAsset, ObjectSize};

/// The program's converted images and fonts, by their declarations' names.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Art {
    /// Each `sprite` and `tiles` declaration's image.
    pub images: BTreeMap<String, ConvertedImage>,
    /// Each `font` declaration's glyphs.
    pub fonts: BTreeMap<String, FontAsset>,
    /// Each `palette` declaration's BGP byte, entry i in bits 2i and 2i+1:
    /// a gray entry's shade, or its color's shade as the host's shading
    /// decided it (09 ▸ Palettes), so both executors read one byte.
    pub palettes: BTreeMap<String, u8>,
    /// Every color the host's shading decided, and what decided it, as
    /// gbcli answered it (`ImagesMade::color_shades`; the shade table ▸
    /// 3): art colors and palette colors alike, pinned ones marked. The
    /// framebuffer draws none of it; `ldh build`'s listing reads it.
    pub shades: Vec<ColorShade>,
}

/// One converted image: gbcli's account of it and its tile data, the
/// `.2bpp` its conversion wrote (16 bytes an 8x8 tile, a sheet's unit its
/// top tile then its bottom).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConvertedImage {
    pub asset: ImageAsset,
    pub data: Vec<u8>,
}

impl ConvertedImage {
    /// The color index 0 to 3 of pixel (`x`, `y`) of tile `index` of the
    /// data; 0 past its end.
    pub fn pixel(&self, index: u32, x: u8, y: u8) -> u8 {
        tile_pixel(self.data.get(index as usize * 16..).unwrap_or(&[]), x, y)
    }

    /// Tile `index`'s 16 bytes; empty past the data's end.
    pub fn tile(&self, index: u32) -> &[u8] {
        let at = index as usize * 16;
        self.data.get(at..at + 16).unwrap_or(&[])
    }

    /// A sheet's object height in tiles: 2 for 8x16 objects, 1 for 8x8.
    pub fn object_tiles(&self) -> u32 {
        match self.asset.object_size {
            Some(ObjectSize::Square) => 1,
            _ => 2,
        }
    }

    /// A sheet's frame size in pixels as converted, `declared` the
    /// sprite's declared size and `object_width` an object's width: each
    /// side padded to whole objects (09 ▸ Shared types across the seam,
    /// Revision 36).
    pub fn frame_px(&self, declared: (u16, u16), object_width: i32) -> (i32, i32) {
        let tall = self.object_tiles() as i32 * 8;
        let w = i32::from(declared.0).max(1);
        let h = i32::from(declared.1).max(1);
        (
            (w + object_width - 1) / object_width * object_width,
            (h + tall - 1) / tall * tall,
        )
    }

    /// Frame `frame`'s objects in a sheet cut into frames of `size`
    /// pixels ([`ConvertedImage::frame_px`]), numbered across and then
    /// down as gbcli numbers them: rows top to bottom and each row left
    /// to right, a clear unit left out, each at its offset in the frame
    /// (04 §7 ▸ Sprites). The interpreter's table places them (oam.rs)
    /// and ldh-assets hands them to the lowering, so the two read gbcli's
    /// tile map one way.
    pub fn frame_objects(
        &self,
        frame: u32,
        size: (i32, i32),
        object_width: i32,
    ) -> Vec<FrameObject> {
        let tall = self.object_tiles();
        let cols = (size.0 / object_width).max(1) as u32;
        let rows = (size.1 / (tall as i32 * 8)).max(1) as u32;
        let across = (self.asset.width / cols).max(1);
        let (fx, fy) = (frame % across * cols, frame / across * rows);
        let mut out = Vec::new();
        for r in 0..rows {
            for c in 0..cols {
                let Some(e) = self.tile_at(fx + c, fy + r) else {
                    continue;
                };
                out.push(FrameObject {
                    dx: c as i32 * object_width,
                    dy: (r * tall * 8) as i32,
                    tile: e.index,
                    flip_x: matches!(e.flip, Flip::X | Flip::Xy),
                    flip_y: matches!(e.flip, Flip::Y | Flip::Xy),
                });
            }
        }
        out
    }

    /// The tile entry of kind `kind` of a tileset drawn by a map of `cell
    /// 8` or, with `cell16`, `cell 16`, and for the latter its tile (`col`,
    /// `row`) of the two by two: kinds count across the strip a cell's
    /// width at a time, so a `cell 16` strip's kind k is the two tiles at
    /// 2 × (k mod per_row) and the two below (09 ▸ the tileset's strip).
    /// None for a tile the strip does not hold. The framebuffer draws
    /// from it and ldh-assets hands it to the lowering, so the two read
    /// the strip one way.
    pub fn kind_tile(
        &self,
        kind: u32,
        cell16: bool,
        col: u8,
        row: u8,
    ) -> Option<&gbcli_protocol::TileEntry> {
        let (tx, ty) = if cell16 {
            let per_row = (self.asset.width / 2).max(1);
            (
                2 * (kind % per_row) + u32::from(col),
                2 * (kind / per_row) + u32::from(row),
            )
        } else {
            let per_row = self.asset.width.max(1);
            (kind % per_row, kind / per_row)
        };
        self.tile_at(tx, ty)
    }

    /// The tile index of source tile (`tx`, `ty`), counted as the image's
    /// tile map counts (one entry a tile, a sheet's one an object); None
    /// for a sheet's transparent unit or a tile outside the image.
    pub fn tile_at(&self, tx: u32, ty: u32) -> Option<&gbcli_protocol::TileEntry> {
        if tx >= self.asset.width {
            return None;
        }
        let at = ty.checked_mul(self.asset.width)?.checked_add(tx)?;
        self.asset.tile_map.get(at as usize)?.as_ref()
    }
}

/// One object of a sheet's frame: its offset in the frame in pixels, its
/// first tile in the image's data (an 8x16 object's bottom tile follows),
/// and the converter's flips of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameObject {
    pub dx: i32,
    pub dy: i32,
    pub tile: u32,
    pub flip_x: bool,
    pub flip_y: bool,
}

/// The color index 0 to 3 of pixel (`x`, `y`) of the 2bpp tile at the
/// start of `data`; 0 where `data` is short.
pub fn tile_pixel(data: &[u8], x: u8, y: u8) -> u8 {
    let at = usize::from(y) * 2;
    let (Some(&lo), Some(&hi)) = (data.get(at), data.get(at + 1)) else {
        return 0;
    };
    let bit = 7 - x;
    (((hi >> bit) & 1) << 1) | ((lo >> bit) & 1)
}
