//! Each declared palette's BGP byte as the lowering takes it
//! ([`ldh_ir::lir::PaletteArt`]), so ldh-lower never sees gbcli's types:
//! the byte built from gbcli's per-color answer (`ImagesMade::
//! color_shades`; the shade table ▸ 3), a gray entry its shade and a hex
//! entry its color's, which the interpreter's art holds by name too, so
//! both executors read one byte.

use ldh_interp::Art;
use ldh_ir::lir::PaletteArt;

/// Every palette `art` holds a byte for, by name.
pub fn palettes(art: &Art) -> Vec<PaletteArt> {
    art.palettes
        .iter()
        .map(|(name, &byte)| PaletteArt {
            name: name.clone(),
            byte,
        })
        .collect()
}
