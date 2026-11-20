//! Every sprite sheet's color indices made its shades (question 886 (a),
//! carrying out question 540 (b)): gbcli numbers a sheet's opaque shades
//! by the shades that sheet uses, lightest first, and answers that order
//! as the sheet's OBP (`ImageAsset::obp`), while both executors draw every
//! sheet through OBP `$E4`, index = shade (the interpreter's framebuffer;
//! the cartridge's OBP0, crates/ldh-gb/src/sprites.asm). So each index is
//! rewritten to the shade the sheet's OBP gives it, and the sheet's OBP
//! becomes `$E4`. Index 0 is clear, so an opaque white pixel, which no
//! index shows under `$E4`, is refused.

use ldh_interp::ConvertedImage;

/// The OBP that shows each index as its own shade.
pub const IDENTITY_OBP: u8 = 0xE4;

/// Why a sheet could not be made its shades.
#[derive(Debug, PartialEq, Eq)]
pub enum Unshaded {
    /// gbcli answered no OBP for the sheet.
    NoObp,
    /// The sheet paints an opaque white pixel.
    OpaqueWhite,
}

/// `image`'s data rewritten so each pixel's index is its shade, and its
/// OBP set to [`IDENTITY_OBP`].
pub fn to_shades(image: &mut ConvertedImage) -> Result<(), Unshaded> {
    let obp = image.asset.obp.ok_or(Unshaded::NoObp)?;
    let shade = [0, 1, 2, 3].map(|i| (obp >> (2 * i)) & 3);
    for row in image.data.as_chunks_mut::<2>().0 {
        let (mut lo, mut hi) = (0u8, 0u8);
        for bit in 0..8 {
            let index = ((row[0] >> bit) & 1) | (((row[1] >> bit) & 1) << 1);
            let s = shade[usize::from(index)];
            if index != 0 && s == 0 {
                return Err(Unshaded::OpaqueWhite);
            }
            lo |= (s & 1) << bit;
            hi |= ((s >> 1) & 1) << bit;
        }
        row[0] = lo;
        row[1] = hi;
    }
    image.asset.obp = Some(IDENTITY_OBP);
    Ok(())
}
