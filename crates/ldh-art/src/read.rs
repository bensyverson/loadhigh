//! Reading an image file's bytes: a PNG or pixel text, told apart as gbcli
//! tells them (crates/build/src/images/pixels.rs ▸ `Pixels::read`), pixel
//! text by gbcli's own parser (`gbcli-pixeltext`), its palette entries
//! resolved through the request's palettes.

use gbcli_pixeltext::{Palettes, is_text_name, parse_text};
use gbcli_protocol::NamedPalette;

use crate::error::ArtError;
use crate::png::{self, PngError};
use crate::raster::Raster;

/// A PNG's first eight bytes.
const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

/// The palettes pixel text's `PALETTE N` entries draw: the request's, at 8
/// bits a channel as gbcli reads them back. A plan declares no `dmg` line,
/// so a `dmg N` entry has no color to resolve to.
pub fn palettes(wire: &[&NamedPalette]) -> Palettes {
    Palettes {
        dmg: None,
        named: wire
            .iter()
            .map(|p| (p.name.clone(), p.colors.0.map(|c| c.to_rgb888())))
            .collect(),
    }
}

/// The pixels of the file `file` holding `bytes`. A PNG signature means a
/// PNG; else a file named `.pixels`, or one that starts as pixel text
/// does (a manifest's file may be named anything), is read as pixel text;
/// anything else is judged a PNG, and refused as one.
pub fn read(file: &str, bytes: &[u8], palettes: &Palettes) -> Result<Raster, ArtError> {
    let base = file.rsplit(['/', '\\']).next().unwrap_or(file);
    let body = bytes.strip_prefix("\u{FEFF}".as_bytes()).unwrap_or(bytes);
    let text = is_text_name(base) || body.starts_with(b"format ");
    if bytes.starts_with(PNG_SIGNATURE) || !text {
        return png::decode(bytes).map_err(|e| match e {
            PngError::Unsupported(feature) => ArtError::Unsupported {
                file: file.to_owned(),
                feature,
            },
            PngError::Corrupt(why) => ArtError::Undecodable {
                file: file.to_owned(),
                why,
            },
        });
    }
    let undecodable = |why: String| ArtError::Undecodable {
        file: file.to_owned(),
        why,
    };
    let text = std::str::from_utf8(bytes)
        .map_err(|_| undecodable("neither a PNG nor UTF-8 pixel text".into()))?;
    let picture = parse_text(text).map_err(|e| {
        undecodable(format!(
            "pixel text, line {}: {} ({})",
            e.line, e.message, e.remedy
        ))
    })?;
    let raster = picture.raster(palettes).map_err(|e| {
        undecodable(format!(
            "pixel text, line {}: {} ({})",
            e.line, e.message, e.remedy
        ))
    })?;
    Ok(Raster {
        width: raster.width,
        height: raster.height,
        rgba: raster.rgba,
    })
}
