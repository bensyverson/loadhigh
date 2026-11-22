//! The names the asset plan sends gbcli for a game's images and fonts, and
//! the symbols gbcli makes of them and of the palettes (09 ▸ Names and
//! paths gbcli refuses, which `ldh check` catches first). One definition,
//! read by ldh-assets' plan, which sends these names and picks a palette's
//! stand-in by them, and by the checker's D-PALETTE-LABEL, which refuses
//! what gbcli would refuse of them (review rv242 F2 and F4).
//!
//! gbcli's rule, ported from its source (crates/build/src/images): an
//! image's labels and constants come from its file stem (find.rs ▸
//! `stems`, `source`), and emit.rs ▸ `symbols` adds each kind's suffixes; a
//! named palette `name` defines `Palette<Name>`, `Palette<Name>End` and
//! `PALETTE_<NAME>`, `<Name>` being each word between `_`s capitalized and
//! the `_`s dropped (emit/gbc.rs ▸ `palette_names`, emit.rs ▸
//! `palette_symbols`), and each sprite sheet's copy of it
//! `<Sheet>Palette<Name>` and its `End` (`swap_symbols`); a sheet's
//! `<Label>Frame<n>` counts for any `n` (find.rs ▸ `frame_of`). gbcli
//! refuses a palette whose symbols another palette, an image or a copy
//! already defines (find.rs ▸ `palette_collision`; palettes/labels.rs), so
//! `x2` and `x_2` are both `PaletteX2`, and a sheet whose stem is
//! `palette` defines `PaletteTilesEnd`, as a palette `tiles_end` does.
//! gbcli checks only a conversion that has an image (pipeline.rs), and
//! the checker refuses such palettes with or without one, on purpose (08
//! D-PALETTE-LABEL ▸ Corrected 2026-11-22).

use std::collections::{BTreeMap, BTreeSet};

use super::decl::{AssetDecl, PartDecl, Program};
use super::ty::AssetKind;
use super::{AssetData, is_palette_name};

/// The image kinds gbcli converts: its `bg`, `sprites` and `tiles`
/// folders.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImageDir {
    /// A `picture` (09 ▸ Names and paths).
    Bg,
    /// A `sprite`'s sheet, or a later part's.
    Sprites,
    /// A `tiles` declaration with art of its own (not an `animtiles`).
    Tiles,
}

/// One declaration's name as the plan sends it to gbcli: an image or a
/// font.
#[derive(Clone, Debug)]
pub struct SentName<'a> {
    pub decl: &'a AssetDecl,
    /// The later part of `decl` sent as a sheet of its own, if this is
    /// one (09 ▸ Sprite parts).
    pub part: Option<&'a PartDecl>,
    /// The file stem the manifest names it by ([`Stems`]).
    pub stem: String,
}

impl SentName<'_> {
    /// The image kind it is sent as; None for a font.
    pub fn image(&self) -> Option<ImageDir> {
        match self.decl.kind {
            AssetKind::Sprite => Some(ImageDir::Sprites),
            AssetKind::Tiles => Some(ImageDir::Tiles),
            AssetKind::Picture => Some(ImageDir::Bg),
            _ => None,
        }
    }
}

/// `program`'s asset declarations in declaration order (the typed AST lists
/// them by name).
pub fn declaration_order(program: &Program) -> Vec<&AssetDecl> {
    let mut assets: Vec<&AssetDecl> = program.assets.iter().collect();
    assets.sort_by_key(|a| (a.origin.file, a.origin.span.start));
    assets
}

/// Every image and font of `program` as the plan sends it, in declaration
/// order, a sprite's later parts after it: each `sprite`, each later part
/// with a sheet of its own, each `tiles` but an `animtiles` (which has no
/// image of its own), each `picture` and each `font`.
pub fn sent_names(program: &Program) -> Vec<SentName<'_>> {
    let mut stems = Stems::default();
    let mut out = Vec::new();
    for decl in declaration_order(program) {
        let sent = match (decl.kind, &decl.data) {
            (AssetKind::Sprite, AssetData::Sprite { .. }) => true,
            (AssetKind::Tiles, AssetData::AnimTiles(_)) => false,
            (AssetKind::Tiles, _) => true,
            (AssetKind::Picture, AssetData::Picture { .. }) => true,
            (AssetKind::Font, AssetData::Font { .. }) => true,
            _ => false,
        };
        if !sent {
            continue;
        }
        out.push(SentName {
            decl,
            part: None,
            stem: stems.take(&decl.name),
        });
        if decl.kind != AssetKind::Sprite {
            continue;
        }
        for part in decl.parts.iter().filter(|p| p.path.is_some()) {
            out.push(SentName {
                decl,
                part: Some(part),
                stem: stems.take(&format!("{}{}", decl.name, part.name)),
            });
        }
    }
    out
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
/// A palette's symbols can still meet an image's (`palette` and
/// `tiles_end`): [`Symbols`] judges those.
#[derive(Default)]
pub struct Stems {
    taken: BTreeSet<String>,
}

impl Stems {
    /// The name for declaration `name`, now taken.
    pub fn take(&mut self, name: &str) -> String {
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

/// gbcli's label of the named palette `name`: `Palette`, then each word
/// between `_`s capitalized, the `_`s dropped (`x_2` is `PaletteX2`).
pub fn palette_label(name: &str) -> String {
    format!("Palette{}", capitalized(name.split('_')))
}

/// Every symbol the named palette `name` defines: its label, the label's
/// `End`, and `PALETTE_<NAME>`.
fn palette_symbols(name: &str) -> [String; 3] {
    let label = palette_label(name);
    let end = format!("{label}End");
    [label, end, format!("PALETTE_{}", name.to_ascii_uppercase())]
}

/// The symbols a sheet labeled `sheet` defines for its copy of the named
/// palette `name`: `<Sheet>Palette<Name>` and its `End`.
fn swap_symbols(sheet: &str, name: &str) -> [String; 2] {
    let swap = format!("{sheet}{}", palette_label(name));
    let end = format!("{swap}End");
    [swap, end]
}

/// Each non-empty word capitalized, joined.
fn capitalized<'w>(words: impl Iterator<Item = &'w str>) -> String {
    words
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut c = w.chars();
            let first = c.next().map(|f| f.to_ascii_uppercase());
            first.into_iter().chain(c).collect::<String>()
        })
        .collect()
}

/// gbcli's label and constant stems for an image's file stem: `hero-frame`
/// is `HeroFrame` and `HERO_FRAME`.
fn image_stems(stem: &str) -> (String, String) {
    let words = || stem.split(['_', '-']).filter(|w| !w.is_empty());
    let constant = words()
        .map(|w| w.to_ascii_uppercase())
        .collect::<Vec<_>>()
        .join("_");
    (capitalized(words()), constant)
}

/// Every symbol an image of `dir` defines from its label and constant
/// stems, its GBC ones included (gbcli reserves them on either target),
/// but a sheet's frames (see [`Symbols`]).
fn image_symbols(dir: ImageDir, label: &str, constant: &str) -> Vec<String> {
    let (labels, constants): (&[&str], &[&str]) = match dir {
        ImageDir::Bg => (
            &[
                "Tiles",
                "TilesEnd",
                "Tilemap",
                "TilemapEnd",
                "TilesGbc",
                "TilesGbcEnd",
                "Attrmap",
                "AttrmapEnd",
                "Palettes",
                "PalettesEnd",
            ],
            &["WIDTH", "HEIGHT", "TILES", "BGP", "PALETTES"],
        ),
        ImageDir::Sprites => (
            &["Tiles", "TilesEnd", "Frames", "TilesGbc", "TilesGbcEnd"],
            &["TILES", "FRAMES", "FRAME_WIDTH", "FRAME_HEIGHT", "OBP"],
        ),
        ImageDir::Tiles => (
            &[
                "Tiles",
                "TilesEnd",
                "TilesGbc",
                "TilesGbcEnd",
                "Attrs",
                "AttrsEnd",
                "Palettes",
                "PalettesEnd",
            ],
            &["TILES", "PALETTES"],
        ),
    };
    let labels = labels.iter().map(|s| format!("{label}{s}"));
    labels
        .chain(constants.iter().map(|s| format!("{constant}_{s}")))
        .collect()
}

/// What defines a symbol in the program gbcli writes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SymbolOwner {
    /// The image at this index of the images [`Symbols::of_images`] took.
    Image(usize),
    /// The frames (`<Label>Frame<n>`) of the sheet at this index.
    Frames(usize),
    /// A named palette.
    Palette(String),
    /// The sheet at this index's copy of a named palette.
    Swap(usize, String),
}

/// A symbol a palette would define that something already defines.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Clash {
    pub symbol: String,
    /// What already defines it.
    pub with: SymbolOwner,
    /// What of the new palette defines it: the palette, or a sheet's copy.
    pub by: SymbolOwner,
}

/// The symbols gbcli's program defines for a game's images and the palettes
/// added so far, each palette's sheet copies included.
pub struct Symbols {
    by_symbol: BTreeMap<String, SymbolOwner>,
    /// Each image's label stem and whether it is a sheet, by index.
    images: Vec<(String, bool)>,
}

impl Symbols {
    /// The symbols of `images`, each a kind and a file stem as sent: two
    /// images never share one, since their stems are [`Stems`]'s.
    pub fn of_images<'s>(images: impl IntoIterator<Item = (ImageDir, &'s str)>) -> Self {
        let mut out = Symbols {
            by_symbol: BTreeMap::new(),
            images: Vec::new(),
        };
        for (i, (dir, stem)) in images.into_iter().enumerate() {
            let (label, constant) = image_stems(stem);
            for symbol in image_symbols(dir, &label, &constant) {
                out.by_symbol.insert(symbol, SymbolOwner::Image(i));
            }
            out.images.push((label, dir == ImageDir::Sprites));
        }
        out
    }

    /// Each symbol the named palette `name` defines, and each sheet's copy
    /// of it, with which defines it.
    fn of_palette(&self, name: &str) -> Vec<(String, SymbolOwner)> {
        let own = palette_symbols(name).map(|s| (s, SymbolOwner::Palette(name.to_owned())));
        let sheets = self.images.iter().enumerate().filter(|(_, (_, s))| *s);
        let copies = sheets.flat_map(|(i, (label, _))| {
            swap_symbols(label, name).map(|s| (s, SymbolOwner::Swap(i, name.to_owned())))
        });
        own.into_iter().chain(copies).collect()
    }

    /// The first symbol the named palette `name` would define, itself or
    /// as a sheet's copy, that is already defined: by an image, a sheet's
    /// frames, a palette added before, or a copy of one.
    pub fn clash(&self, name: &str) -> Option<Clash> {
        self.of_palette(name).into_iter().find_map(|(symbol, by)| {
            let with = self
                .by_symbol
                .get(&symbol)
                .cloned()
                .or_else(|| self.frames_of(&symbol).map(SymbolOwner::Frames))?;
            Some(Clash { symbol, with, by })
        })
    }

    /// Adds the named palette `name` and its sheet copies.
    pub fn add(&mut self, name: &str) {
        for (symbol, by) in self.of_palette(name) {
            self.by_symbol.entry(symbol).or_insert(by);
        }
    }

    /// The sheet whose frame label `symbol` would be, `<Label>Frame<n>`,
    /// `n` as a frame list writes it (no leading zero).
    fn frames_of(&self, symbol: &str) -> Option<usize> {
        self.images.iter().position(|(label, sheet)| {
            *sheet
                && symbol
                    .strip_prefix(label.as_str())
                    .and_then(|rest| rest.strip_prefix("Frame"))
                    .and_then(|n| n.parse::<usize>().ok().map(|v| v.to_string() == n))
                    .unwrap_or(false)
        })
    }
}

/// The images `sent` sends, in order, as [`Symbols::of_images`] takes them.
pub fn sent_images<'s>(sent: &'s [SentName<'_>]) -> Vec<(ImageDir, &'s str)> {
    sent.iter()
        .filter_map(|s| Some((s.image()?, s.stem.as_str())))
        .collect()
}

/// The palettes of `program` sent under their own names, in declaration
/// order: each whose name gbcli takes ([`is_palette_name`]); any other is
/// sent under a stand-in (ldh-assets' plan).
pub fn named_palettes(program: &Program) -> Vec<&AssetDecl> {
    declaration_order(program)
        .into_iter()
        .filter(|a| a.kind == AssetKind::Palette && is_palette_name(&a.name))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clash(images: &[(ImageDir, &str)], palettes: &[&str]) -> Option<Clash> {
        let mut s = Symbols::of_images(images.iter().copied());
        for p in palettes {
            if let Some(c) = s.clash(p) {
                return Some(c);
            }
            s.add(p);
        }
        None
    }

    #[test]
    fn labels_as_gbcli_makes_them() {
        assert_eq!(palette_label("x_2"), "PaletteX2");
        assert_eq!(palette_label("a__b"), "PaletteAB");
        assert_eq!(palette_label("forest"), "PaletteForest");
        assert_eq!(
            image_stems("hero-frame"),
            ("HeroFrame".into(), "HERO_FRAME".into())
        );
    }

    #[test]
    fn palettes_of_one_label_clash() {
        let c = clash(&[], &["x_2", "y", "x2"]).expect("a clash");
        assert_eq!(c.symbol, "PaletteX2");
        assert_eq!(c.with, SymbolOwner::Palette("x_2".into()));
        assert_eq!(c.by, SymbolOwner::Palette("x2".into()));
        assert_eq!(
            clash(&[], &["a_b", "a__b"]).map(|c| c.symbol),
            Some("PaletteAB".into())
        );
        // A palette's `End` against another's label.
        assert_eq!(
            clash(&[], &["x", "x_end"]).map(|c| c.symbol),
            Some("PaletteXEnd".into())
        );
        // rgbasm's labels are case-sensitive: `PaletteAB`, `PaletteAb`.
        assert_eq!(clash(&[], &["a_b", "ab"]), None);
    }

    #[test]
    fn a_palette_clashes_with_an_images_symbols_and_frames() {
        let sheet = [(ImageDir::Sprites, "palette")];
        let c = clash(&sheet, &["tiles_end"]).expect("a clash");
        assert_eq!(
            (c.symbol.as_str(), c.with),
            ("PaletteTilesEnd", SymbolOwner::Image(0))
        );
        assert_eq!(
            clash(&sheet, &["frame_width"]).map(|c| c.symbol),
            Some("PALETTE_FRAME_WIDTH".into())
        );
        let c = clash(&sheet, &["frame_0"]).expect("a frame");
        assert_eq!(
            (c.symbol.as_str(), c.with),
            ("PaletteFrame0", SymbolOwner::Frames(0))
        );
        // `Frame01` is no frame list's spelling.
        assert_eq!(clash(&sheet, &["frame01"]), None);
        assert_eq!(
            clash(&[(ImageDir::Bg, "palette")], &["palettes"]).map(|c| c.symbol),
            Some("PalettePalettes".into())
        );
        assert_eq!(clash(&[(ImageDir::Tiles, "palette")], &["frames"]), None);
    }

    #[test]
    fn a_sheets_copies_clash_as_its_palettes_do() {
        let sheet = [(ImageDir::Sprites, "hero")];
        let c = clash(&sheet, &["x_2", "x2"]).expect("a clash");
        assert_eq!(c.symbol, "PaletteX2");
        assert_eq!(clash(&sheet, &["ice", "fire"]), None);
    }
}
