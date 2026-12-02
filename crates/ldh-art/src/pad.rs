//! A sheet's frames padded with clear rows (rulings ▸ Eighty-ninth round
//! 3, question 565 (a)): each frame row moved down to its padded place and
//! the gap under it clear, as ldh-assets does on gbcli's pixel text.

use crate::raster::{Raster, Rgba};
use crate::request::FramePad;

const CLEAR: Rgba = [0, 0, 0, 0];

/// `sheet` with each row of frames padded to `pad.padded` high; why not,
/// when the sheet is not whole frames of the declared size.
pub fn pad(sheet: &Raster, pad: FramePad) -> Result<Raster, String> {
    if pad.width == 0 || pad.height == 0 || pad.padded < pad.height {
        return Err(format!(
            "{}x{} frames cannot be padded to {} high",
            pad.width, pad.height, pad.padded
        ));
    }
    if !sheet.height.is_multiple_of(pad.height) || !sheet.width.is_multiple_of(pad.width) {
        return Err(format!(
            "a {}x{} sheet is not whole {}x{} frames",
            sheet.width, sheet.height, pad.width, pad.height
        ));
    }
    let width = sheet.width as usize;
    let bands = (sheet.height / pad.height) as usize;
    let (band, padded) = (pad.height as usize, pad.padded as usize);
    let mut rgba = Vec::with_capacity(width * bands * padded);
    for b in 0..bands {
        rgba.extend_from_slice(&sheet.rgba[b * band * width..(b + 1) * band * width]);
        rgba.resize((b + 1) * padded * width, CLEAR);
    }
    Ok(Raster {
        width: sheet.width,
        height: (bands * padded) as u32,
        rgba,
    })
}
