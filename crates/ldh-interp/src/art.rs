//! The art the framebuffer draws, as a host hands it in (07 ▸ Portability:
//! the core does no I/O). The conversion is gbcli's `assets` op, which
//! ldh-assets calls; what comes back is gbcli's own types and the tile
//! data the conversion kept, so nothing here twins a gbcli wire type (07 ▸
//! Shared types).

use std::collections::BTreeMap;

use gbcli_protocol::{Flip, FontAsset, ImageAsset, ObjectSize};

/// The program's converted images and fonts, by their declarations' names.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Art {
    /// Each `sprite` and `tiles` declaration's image.
    pub images: BTreeMap<String, ConvertedImage>,
    /// Each `font` declaration's glyphs.
    pub fonts: BTreeMap<String, FontAsset>,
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
        let at = index as usize * 16 + usize::from(y) * 2;
        let (Some(&lo), Some(&hi)) = (self.data.get(at), self.data.get(at + 1)) else {
            return 0;
        };
        let bit = 7 - x;
        (((hi >> bit) & 1) << 1) | ((lo >> bit) & 1)
    }

    /// A sheet's object height in tiles: 2 for 8x16 objects, 1 for 8x8.
    pub fn object_tiles(&self) -> u32 {
        match self.asset.object_size {
            Some(ObjectSize::Square) => 1,
            _ => 2,
        }
    }

    /// A sheet's frame size in pixels, `object_width` an object's width:
    /// frames side by side across it.
    pub fn frame_px(&self, object_width: i32) -> (i32, i32) {
        let frames = self.asset.frames.unwrap_or(1).max(1);
        let cols = (self.asset.width / frames) as i32;
        (cols * object_width, self.asset.height as i32 * 8)
    }

    /// Frame `frame`'s objects, rows top to bottom and each row left to
    /// right, a clear unit left out, each at its offset in the frame
    /// (04 §7 ▸ Sprites). The interpreter's table places them
    /// (oam.rs) and ldh-assets hands them to the lowering, so the two
    /// read gbcli's tile map one way.
    pub fn frame_objects(&self, frame: u32, object_width: i32) -> Vec<FrameObject> {
        let frames = self.asset.frames.unwrap_or(1).max(1);
        let cols = self.asset.width / frames;
        let tall = self.object_tiles();
        let rows = self.asset.height / tall;
        let mut out = Vec::new();
        for r in 0..rows {
            for c in 0..cols {
                let Some(e) = self.tile_at(frame * cols + c, r) else {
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
