//! What a host hands the converter: the images' bytes and the project's
//! palettes, shaped as ldh-assets' plan shapes gbcli's manifest.

use gbcli_protocol::{NamedPalette, ObjectSize, ShadePin};

/// A sheet whose frames are padded with clear rows to a taller frame, so
/// every sheet is cut in 8x16 objects (ldh-assets `Pad`; question 565 (a)).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FramePad {
    /// The declared frame size in pixels.
    pub width: u32,
    pub height: u32,
    /// The frame's height once padded.
    pub padded: u32,
}

/// A `dmg` override sheet: the DMG version a project draws by hand beside
/// color art, which replaces it on the DMG.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Override {
    /// The file, as errors name it.
    pub file: String,
    /// Its bytes, a PNG or pixel text.
    pub bytes: Vec<u8>,
}

/// One image: where it came from and its bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImageIn {
    /// The declaration's name, which the art is keyed by.
    pub name: String,
    /// The file stem the manifest names it by, from which its label comes.
    pub stem: String,
    /// The manifest's name for it under `assets/`: `sprites/hero.16x16.png`,
    /// `tiles/level.png` or `bg/town.png`. Its directory sets the kind and a
    /// sheet's `WxH` the frame size.
    pub image: String,
    /// The file, as errors name it.
    pub file: String,
    /// The file's bytes: a PNG, or pixel text (told apart by content, as
    /// gbcli does).
    pub bytes: Vec<u8>,
    /// How the sheet's frames are padded, if they are.
    pub pad: Option<FramePad>,
    /// Whether the sheet loads whole into VRAM (a parted sprite's does not).
    pub resident: bool,
    /// The `dmg` override sheet, the DMG version of this color art.
    pub dmg: Option<Override>,
}

/// One font: where it came from and its `.yaff` text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FontIn {
    /// The declaration's name, which the art's fonts are keyed by.
    pub name: String,
    /// The manifest's name for it under `assets/` (`fonts/main.yaff`), whose
    /// stem sets the font's label.
    pub font: String,
    /// The file, as errors name it.
    pub file: String,
    /// Its bytes: UTF-8 YAFF text.
    pub bytes: Vec<u8>,
}

/// One song: where it came from and its bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SongIn {
    /// The declaration's name, which the song's labels are scoped by.
    pub name: String,
    /// The file, as errors name it (and as gbcli's `song` op would be
    /// handed it).
    pub file: String,
    /// Its bytes: a hUGETracker `.uge` or gbcli song text, told apart by
    /// content.
    pub bytes: Vec<u8>,
}

/// One entry of a palette as its declaration wrote it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaletteEntry {
    /// A shade, 0 (white) to 3 (black): its own, whatever the rule.
    Gray(u8),
    /// A color: the shade the project's rule gives it.
    Rgb([u8; 3]),
}

/// One palette: the wire's copy of it (the colors gbcli's shade answer
/// covers) beside its entries as written, which its byte is built from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PaletteIn {
    /// The declaration's name, which the art's palettes are keyed by.
    pub name: String,
    pub wire: NamedPalette,
    pub entries: [PaletteEntry; 4],
}

/// A game's images, fonts and palettes to convert together: the shade rule
/// is chosen once over every color of every image.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    pub images: Vec<ImageIn>,
    /// Fonts are read whole (every glyph, as `assets` answers a request
    /// that names none), apart from the shade rule.
    pub fonts: Vec<FontIn>,
    pub palettes: Vec<PaletteIn>,
    /// The game's songs in declaration order, which [`convert_songs`]
    /// (crate::convert_songs) converts apart from the art.
    pub songs: Vec<SongIn>,
    pub pins: Vec<ShadePin>,
    /// Every sheet's object size: ldh sends 8x16 (R14).
    pub objects: ObjectSize,
}

impl Default for Request {
    fn default() -> Self {
        Request {
            images: Vec::new(),
            fonts: Vec::new(),
            palettes: Vec::new(),
            songs: Vec::new(),
            pins: Vec::new(),
            objects: ObjectSize::Tall,
        }
    }
}
