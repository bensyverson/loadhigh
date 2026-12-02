//! Which DMG shade each color becomes: gbcli's rule (crates/build/src/
//! images/shades.rs), for a project with no `dmg` line. The shade is decided
//! once for the whole project, so one color is one shade in every image:
//! every color a known palette holds maps exactly, else lightness is
//! stretched over the project's colors (lightest shade 0, darkest shade 3)
//! and each takes the nearest shade, or with one lightness the plain
//! nearest shade. A pin then overrides its own color only.

use std::collections::{BTreeMap, BTreeSet};

use gbcli_protocol::{
    ColorShade, GbcPalette, KnownPalette, NamedPalette, Rgb555, ShadePin, ShadeRule, ShadeSource,
};

use crate::raster::{Raster, Rgba};

/// A color as the hardware holds it: RGB555, each channel's top 5 bits.
/// Colors with one key draw as one color.
pub type Key = [u8; 3];

pub fn key(c: Rgba) -> Key {
    Rgb555::from_rgb888(c[0], c[1], c[2]).channels()
}

/// Lightness as rgbgfx weighs it: 2126 R + 7152 G + 722 B.
fn luminance(c: Rgba) -> u32 {
    2126 * u32::from(c[0]) + 7152 * u32::from(c[1]) + 722 * u32::from(c[2])
}

const WHITE_LUMINANCE: u32 = 255 * 10_000;

/// A known palette's colors, shade 0 first.
fn known_colors(p: KnownPalette) -> [u32; 4] {
    match p {
        KnownPalette::DmgGrays => [0xFFFFFF, 0xAAAAAA, 0x555555, 0x000000],
        KnownPalette::PeaGreens => [0x9BBC0F, 0x8BAC0F, 0x306230, 0x0F380F],
        KnownPalette::GbStudioGreens => [0xE0F8CF, 0x86C06C, 0x306850, 0x071821],
        KnownPalette::PocketGrays => [0xC2CE93, 0x818D66, 0x3A4C3A, 0x07100E],
    }
}

fn rgba(hex: u32) -> Rgba {
    [(hex >> 16) as u8, (hex >> 8) as u8, hex as u8, 0xFF]
}

/// An image's colors (fully transparent pixels excluded), one a key, most
/// used first, each as its key's most used RGBA value (the smaller on a
/// tie), with the key's pixel count (gbcli's `census::colors`).
pub fn colors(pixels: &Raster) -> Vec<(Rgba, u32)> {
    let mut count: BTreeMap<Rgba, u32> = BTreeMap::new();
    for &p in pixels.rgba.iter().filter(|p| p[3] != 0) {
        *count.entry(p).or_default() += 1;
    }
    let mut by_key: BTreeMap<Key, (Rgba, u32, u32)> = BTreeMap::new();
    for (c, n) in count {
        let (best, most, total) = by_key.entry(key(c)).or_insert((c, 0, 0));
        if n > *most {
            (*best, *most) = (c, n);
        }
        *total += n;
    }
    let mut colors: Vec<(Rgba, u32)> = by_key.into_values().map(|(c, _, n)| (c, n)).collect();
    colors.sort_by_key(|&(c, n)| (std::cmp::Reverse(n), c));
    colors
}

/// Every color of every image, one per key: the key's most used value in
/// the image that uses it most (the first such image on a tie), in key
/// order (gbcli's `project_colors`).
pub fn project_colors<'a>(images: impl Iterator<Item = &'a Raster>) -> Vec<Rgba> {
    let mut best: BTreeMap<Key, (Rgba, u32)> = BTreeMap::new();
    for p in images {
        for (c, n) in colors(p) {
            let entry = best.entry(key(c)).or_insert((c, n));
            if n > entry.1 {
                *entry = (c, n);
            }
        }
    }
    best.into_values().map(|(c, _)| c).collect()
}

/// What a rule makes of a color, including one no image has.
#[derive(Clone, Copy, Debug)]
enum Mapping {
    /// The nearest of four colors, shade 0 first (a known palette).
    Entries(GbcPalette),
    /// Lightness over the art's range; a color past either end takes that
    /// end's shade.
    Stretched { lightest: u32, darkest: u32 },
    /// The plain nearest shade of its lightness.
    Lightness,
}

impl Mapping {
    fn shade(self, c: Rgba) -> u8 {
        match self {
            Mapping::Entries(entries) => nearest_entry(&entries, c),
            Mapping::Stretched { lightest, darkest } => {
                round_shade(lightest.saturating_sub(luminance(c)), lightest - darkest).min(3)
            }
            Mapping::Lightness => round_shade(WHITE_LUMINANCE - luminance(c), WHITE_LUMINANCE),
        }
    }
}

/// `dark` of `span` as the nearest of shades 0-3.
fn round_shade(dark: u32, span: u32) -> u8 {
    ((u64::from(dark) * 6 + u64::from(span)) / (u64::from(span) * 2)) as u8
}

/// The shade of the entry nearest `c`, both in RGB555 (ties go lighter).
fn nearest_entry(entries: &GbcPalette, c: Rgba) -> u8 {
    let c = key(c);
    let distance = |s: u8| -> u32 {
        let e = entries.0[usize::from(s)].channels();
        (0..3)
            .map(|i| (i32::from(e[i]) - i32::from(c[i])).pow(2) as u32)
            .sum()
    };
    (0..4u8).min_by_key(|&s| distance(s)).unwrap_or(0)
}

/// The project's shades: the rule that chose them, and each color's.
#[derive(Debug)]
pub struct Shading {
    rule: ShadeRule,
    by_key: BTreeMap<Key, u8>,
    /// The pinned colors' shades, which `by_key` already holds for the art.
    pins: BTreeMap<Key, u8>,
    /// The colors the DMG art draws: every project color, less those only a
    /// discarded color sheet carries ([`Shading::drawing`]).
    drawn: BTreeSet<Key>,
    mapping: Mapping,
}

impl Shading {
    /// The rule over `colors`, every color in the project.
    pub fn choose(colors: &[Rgba]) -> Shading {
        let shading = |rule, mapping: Mapping| Shading {
            rule,
            by_key: colors.iter().map(|&c| (key(c), mapping.shade(c))).collect(),
            pins: BTreeMap::new(),
            drawn: colors.iter().map(|&c| key(c)).collect(),
            mapping,
        };
        // Without colors no palette holds them: the plain nearest rule,
        // rather than a known palette by vacuous truth.
        if colors.is_empty() {
            return shading(ShadeRule::Nearest, Mapping::Lightness);
        }
        for p in KnownPalette::ALL {
            let entries = GbcPalette(known_colors(p).map(|hex| {
                let [r, g, b, _] = rgba(hex);
                Rgb555::from_rgb888(r, g, b)
            }));
            let keys = entries.0.map(Rgb555::channels);
            if colors.iter().all(|&c| keys.contains(&key(c))) {
                return shading(ShadeRule::Known, Mapping::Entries(entries));
            }
        }
        let lightest = colors.iter().map(|&c| luminance(c)).max().unwrap_or(0);
        let darkest = colors.iter().map(|&c| luminance(c)).min().unwrap_or(0);
        if lightest == darkest {
            return shading(ShadeRule::Nearest, Mapping::Lightness);
        }
        shading(
            ShadeRule::Stretched,
            Mapping::Stretched { lightest, darkest },
        )
    }

    /// This shading with `colors` the ones the target's art draws: the rule
    /// still chose over every color, so no shade moves, but a color only a
    /// discarded color sheet carries (a `dmg` override replaces it) is no
    /// longer art (gbcli's `Shading::drawing`).
    pub fn drawing(mut self, colors: &[Rgba]) -> Shading {
        self.drawn = colors.iter().map(|&c| key(c)).collect();
        self
    }

    /// This shading with `pins` applied: each pinned color takes its pin's
    /// shade, in the art and in any palette; every other color keeps its
    /// shade.
    pub fn pinned(mut self, pins: &[ShadePin]) -> Shading {
        for pin in pins {
            let k = pin.color.channels();
            self.pins.insert(k, pin.shade);
            if let Some(shade) = self.by_key.get_mut(&k) {
                *shade = pin.shade;
            }
        }
        self
    }

    /// The shade of `c`, a color `choose` was given.
    pub fn shade(&self, c: Rgba) -> u8 {
        self.by_key[&key(c)]
    }

    /// The shade of any color: its pin's, else an art color's own, else
    /// what the rule makes of it.
    fn any(&self, c: Rgb555) -> u8 {
        let [r, g, b] = c.to_rgb888();
        let c = [r, g, b, 0xFF];
        let k = key(c);
        self.pins
            .get(&k)
            .or_else(|| self.by_key.get(&k))
            .copied()
            .unwrap_or_else(|| self.mapping.shade(c))
    }

    /// Every art color's shade and every color of `palettes`', each once,
    /// sorted by its RGB555 word, with what decided it (gbcli's
    /// `Shading::color_shades`).
    pub fn color_shades(&self, palettes: &[NamedPalette]) -> Vec<ColorShade> {
        let art = self
            .by_key
            .keys()
            .filter_map(|&[r, g, b]| Rgb555::new(r, g, b));
        let named = palettes.iter().flat_map(|p| p.colors.0);
        let colors: BTreeMap<u16, Rgb555> = art.chain(named).map(|c| (c.word(), c)).collect();
        colors
            .into_values()
            .map(|color| ColorShade {
                color,
                shade: self.any(color),
                art: self.drawn.contains(&color.channels()),
                rule: if self.pins.contains_key(&color.channels()) {
                    ShadeSource::Pinned
                } else {
                    self.rule.into()
                },
            })
            .collect()
    }
}
