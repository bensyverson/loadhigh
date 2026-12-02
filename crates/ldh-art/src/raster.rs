//! An image as RGBA pixels.

/// One pixel: red, green, blue, alpha.
pub type Rgba = [u8; 4];

/// An image's pixels, row-major.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Raster {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<Rgba>,
}

impl Raster {
    /// The pixel at (`x`, `y`).
    pub fn at(&self, x: u32, y: u32) -> Rgba {
        self.rgba[(y * self.width + x) as usize]
    }
}
