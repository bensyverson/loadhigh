//! A game's asset declarations resolved to files, as the manifest gbcli's
//! `assets` op converts (09 ▸ Shared types across the seam): each `sprite`,
//! `tiles` and `picture` an image named as a project would hold it under `assets/`
//! (`sprites/hero.16x16.png`, which sets a sheet's frame size; `tiles/
//! level.png`), each font a font, each under a name of the plan's
//! own ([`Stems`]), never the declaration's, so gbcli's labels never meet.
//! A declaration without `from` reads `assets/<kind>/<name>.png` (09 ▸ How
//! the language references assets). Paths resolve against the game's
//! folder.
//!
//! The declarations are read from the typed AST alone (rulings ▸
//! Eighty-eighth round 14, question 541): its path, a sprite's size and
//! target sheets, a font's width, and which `tiles` handle is an
//! `animtiles` (no image of its own). Each `picture` is a background,
//! `bg/<stem>.png` (Revision 875). A `variable` font is a manifest font
//! too: a text in it is laid out by its glyphs' widths (leaf Wd6vYo).
//! Each `shade` item's pin goes with them (`pins`, question 993), ahead
//! of every automatic rule.

use std::collections::BTreeSet;
use std::path::Path;

use gbcli_protocol::{
    AssetManifest, GbcPalette, ManifestFont, ManifestImage, NamedPalette, ObjectSize, Rgb555,
    ShadePin,
};
use ldh_ir::ast::{AssetData, AssetDecl, AssetKind, PaletteColor, Program, is_palette_name};

/// A sheet whose frame height is a multiple of 8 but not 16, converted
/// with each frame padded by clear rows below it to `padded` high, so
/// gbcli cuts it in 8x16 objects, edition 1's one object size (R14;
/// rulings ▸ Eighty-ninth round 3, question 565 (a)).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pad {
    /// The declared frame size in pixels.
    pub width: u32,
    pub height: u32,
    /// The frame's height once padded, the next multiple of 16.
    pub padded: u32,
}

impl Pad {
    /// The padding a sheet of `width` x `height` frames needs, if any.
    fn of(width: u32, height: u32) -> Option<Pad> {
        (height.is_multiple_of(8) && !height.is_multiple_of(16)).then_some(Pad {
            width,
            height,
            padded: height.next_multiple_of(16),
        })
    }
}

/// One manifest image: its declaration, the name gbcli knows it by, and
/// how its frames are padded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlannedImage {
    /// The declaration's name, which the interpreter's art is keyed by.
    pub name: String,
    /// The file stem the manifest names it by, from which gbcli derives
    /// its labels and its kept data's file (`<kind>/<stem>.2bpp`).
    pub stem: String,
    pub pad: Option<Pad>,
}

/// One manifest palette beside the wire's copy of it: its declaration's
/// name and its four colors as written, which the byte built from
/// gbcli's answer reads (a gray is its shade, a hex color its color's;
/// the shade table ▸ 3).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlannedPalette {
    pub name: String,
    pub colors: [PaletteColor; 4],
}

/// The manifest, and which declaration each of its entries is.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Plan {
    pub manifest: AssetManifest,
    /// Each manifest image's declaration, in the manifest's order.
    pub images: Vec<PlannedImage>,
    /// Each manifest font's declaration name, in the manifest's order.
    pub fonts: Vec<String>,
    /// Each manifest palette's declaration, in the manifest's order.
    pub palettes: Vec<PlannedPalette>,
}

impl Plan {
    /// Whether there is nothing to convert.
    pub fn is_empty(&self) -> bool {
        self.images.is_empty()
            && self.fonts.is_empty()
            && self.manifest.palettes.palettes.is_empty()
            && self.palettes.is_empty()
    }
}

/// The plan for `program`'s declarations, a game in folder `root`, in
/// declaration order (the typed AST lists them by name). Every sheet is
/// cut in 8x16 objects (`objects: 8x16`).
pub fn plan(program: &Program, root: &Path) -> Plan {
    let mut assets: Vec<&AssetDecl> = program.assets.iter().collect();
    assets.sort_by_key(|a| (a.origin.file, a.origin.span.start));
    let mut plan = Plan::default();
    plan.manifest.objects = Some(ObjectSize::Tall);
    // The palette names gbcli takes: each declaration's own where gbcli
    // does, and a stand-in of ldh-assets' where it does not (below).
    let mut sent: BTreeSet<String> = assets
        .iter()
        .filter(|a| a.kind == AssetKind::Palette && is_palette_name(&a.name))
        .map(|a| a.name.clone())
        .collect();
    let mut stems = Stems::default();
    for a in assets {
        let name = &a.name;
        let file_of = |dir: &str, ext: &str| {
            let rel = a
                .path
                .clone()
                .unwrap_or_else(|| format!("assets/{dir}/{name}.{ext}"));
            root.join(rel).display().to_string()
        };
        match (a.kind, &a.data) {
            (AssetKind::Sprite, AssetData::Sprite { size, sheets, .. }) => {
                let (w, h) = (u32::from(size.width), u32::from(size.height));
                let pad = Pad::of(w, h);
                let stem = stems.take(name);
                let dmg = sheets.iter().find(|s| s.target == "dmg");
                plan.manifest.images.push(ManifestImage {
                    image: format!("sprites/{stem}.{w}x{}.png", pad.map_or(h, |p| p.padded)),
                    file: file_of("sprites", "png"),
                    dmg: dmg.map(|d| root.join(&d.path).display().to_string()),
                    // A parted sprite's sheets, its own and each later
                    // part's, are composed into a store in ROM and never
                    // loaded whole (09 ▸ Sprite parts), so gbcli leaves
                    // them out of the object tiles loaded at once
                    // (question 784 (b)).
                    resident: a.parts.is_empty(),
                });
                plan.images.push(PlannedImage {
                    name: name.clone(),
                    stem,
                    pad,
                });
                // Each later part's sheet, its cells the sprite's frame size
                // (09 ▸ Sprite parts), under `sprite.part`.
                for part in &a.parts {
                    let Some(path) = &part.path else { continue };
                    let stem = stems.take(&format!("{name}{}", part.name));
                    plan.manifest.images.push(ManifestImage {
                        image: format!("sprites/{stem}.{w}x{}.png", pad.map_or(h, |p| p.padded)),
                        file: root.join(path).display().to_string(),
                        dmg: None,
                        resident: false,
                    });
                    plan.images.push(PlannedImage {
                        name: format!("{name}.{}", part.name),
                        stem,
                        pad,
                    });
                }
            }
            (AssetKind::Tiles, AssetData::AnimTiles(_)) => {}
            (AssetKind::Tiles, _) => {
                let stem = stems.take(name);
                plan.manifest.images.push(ManifestImage {
                    image: format!("tiles/{stem}.png"),
                    file: file_of("tiles", "png"),
                    dmg: None,
                    resident: true,
                });
                plan.images.push(PlannedImage {
                    name: name.clone(),
                    stem,
                    pad: None,
                });
            }
            // A picture is a background (09 ▸ Names and paths), its tiles
            // and its tile map gbcli's `bg` conversion.
            (AssetKind::Picture, AssetData::Picture { .. }) => {
                let stem = stems.take(name);
                plan.manifest.images.push(ManifestImage {
                    image: format!("bg/{stem}.png"),
                    file: file_of("bg", "png"),
                    dmg: None,
                    resident: true,
                });
                plan.images.push(PlannedImage {
                    name: name.clone(),
                    stem,
                    pad: None,
                });
            }
            (AssetKind::Font, AssetData::Font { .. }) => {
                plan.manifest.fonts.push(ManifestFont {
                    font: format!("fonts/{}.yaff", stems.take(name)),
                    file: file_of("fonts", "yaff"),
                });
                plan.fonts.push(name.clone());
            }
            // Each palette under its own name, which its byte is built
            // for (09 ▸ Palettes). A name gbcli refuses is not sent under
            // that name, since one would stop the whole conversion (09
            // Revision 1254): the checker warns of such a name instead
            // (W-PALETTE-NAME-BUILTIN), its colors go under a stand-in so
            // gbcli's shade answer still covers a hex entry, and the plan
            // keeps the declaration's name and colors for the byte, which
            // is ldh-assets' own.
            (AssetKind::Palette, AssetData::Palette { colors }) => {
                let wire = if is_palette_name(name) {
                    name.clone()
                } else {
                    stand_in(&mut sent)
                };
                plan.manifest.palettes.palettes.push(NamedPalette {
                    name: wire,
                    colors: GbcPalette(colors.map(rgb555)),
                });
                plan.palettes.push(PlannedPalette {
                    name: name.clone(),
                    colors: *colors,
                });
            }
            // Each `shade` item's pin, which gbcli holds ahead of every
            // automatic rule (the shade table ▸ 1): the color truncated
            // to RGB555 — gbcli's identity rule for a color, so `#f80`
            // and `#ff8800` pin one — and the shade its gray names, white
            // 0 to black 3. The checker refuses a color pinned twice
            // (D-SHADE-TWICE) and a shade that is not one of the four
            // grays, so gbcli's own refusals stay out of reach.
            (AssetKind::Shade, AssetData::ShadePin { color, shade }) => {
                plan.manifest.palettes.pins.push(ShadePin {
                    color: Rgb555::from_rgb888(color[0], color[1], color[2]),
                    shade: *shade,
                });
            }
            _ => {}
        }
    }
    plan
}

/// Each color's channels as ldh-ir defines them (09 ▸ Palettes), sent
/// as gbcli's RGB555.
fn rgb555(c: PaletteColor) -> Rgb555 {
    let [r, g, b] = c.rgb888();
    Rgb555::from_rgb888(r, g, b)
}

/// The first palette name gbcli takes that `sent` lacks: `palette`,
/// `palette2`, and so on. A palette whose name gbcli refuses is sent under
/// one, so its colors still get gbcli's shade answer, and its declaration
/// name never reaches gbcli (09 Revision 1254).
fn stand_in(sent: &mut BTreeSet<String>) -> String {
    let mut n = 1;
    loop {
        let candidate = match n {
            1 => "palette".to_owned(),
            _ => format!("palette{n}"),
        };
        if sent.insert(candidate.clone()) {
            return candidate;
        }
        n += 1;
    }
}

/// The names sent to gbcli so far, images and fonts alike (gbcli refuses
/// an image and a font of one label too).
///
/// gbcli makes an image's or a font's labels from the name the manifest
/// gives it, its words between `_` and `-` each capitalized and joined,
/// and its constants from the words upper-cased and joined by `_`; then
/// adds suffixes, each starting upper case (`Tiles`, `FontGlyphs`) or `_`
/// (`_TILES`) (gbcli crates/build/src/images/find.rs ▸ `stems`, emit.rs ▸
/// `symbols`, fonts.rs ▸ `symbols`). It refuses two of one symbol and a
/// name not starting with a letter. Each name sent here is one word, a
/// lower-case letter then lower-case letters and digits, never sent
/// twice: so its label is a capital and then lower case, and its constant
/// all capitals and digits, and no label or constant of one is another's
/// with a suffix added, since a suffix starts upper case or `_` where the
/// longer name goes on lower case or in a digit or a capital. Hence
/// unique and label-safe by construction (rulings ▸ Eighty-ninth round 3,
/// question 564 (a)), and readable: a declaration's own letters and
/// digits, lower-cased, with a number added only where an earlier
/// declaration took the name (`hero_a`, `heroA` are `heroa`, `heroa2`).
#[derive(Default)]
struct Stems {
    taken: BTreeSet<String>,
}

impl Stems {
    /// The name for declaration `name`, now taken.
    fn take(&mut self, name: &str) -> String {
        let word: String = name
            .chars()
            .filter(char::is_ascii_alphanumeric)
            .skip_while(|c| !c.is_ascii_alphabetic())
            .map(|c| c.to_ascii_lowercase())
            .collect();
        let base = if word.is_empty() {
            "asset".to_owned()
        } else {
            word
        };
        let mut stem = base.clone();
        let mut n = 2u32;
        while self.taken.contains(&stem) {
            stem = format!("{base}{n}");
            n += 1;
        }
        self.taken.insert(stem.clone());
        stem
    }
}
