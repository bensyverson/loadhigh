//! `ldh build`'s shade listing (the shade table ▸ 4, question 993):
//! after the build's own summary, the unpinned colors the project's
//! rule had to guess as lines an author pastes back as `shade` pins, each
//! with what decided it — but only when the stretched or nearest rule
//! decided something, for a game drawn in one known palette, or under a
//! `dmg` line, has made its choice by drawing in it. `ldh build --json`
//! carries every such color the rule decided, the pins marked, so an agent
//! can always read the shades its ROM draws.
//!
//! A color is one of them when a pin can move what the ROM draws with it:
//! when gbcli marks it art (`ColorShade::art`, protocol 11), or when it is
//! a **hex** entry of a palette some `bg.pal = NAME` names, whose byte
//! takes the rule's answer for it (ldh-assets shade_table.rs ▸ `byte_of`).
//! A palette no write names keeps no byte in the ROM — ldh-lower's
//! `bg_pal::palettes` lists none without a write, and a write embeds its
//! byte at the site — so a pin on its hex entry moves nothing (**Corrected
//! 2026-11-21, review rv236 F1:** this read "a `palette` the program
//! declares", which carried an unapplied palette's entry and made the
//! `--json` promise, every color a pin can move, false). A palette's
//! **gray** entry is left out: its byte is its own shade, white 0 to black
//! 3, whatever the rule made of the color it was sent as, so listing it
//! would advise a pin that changes nothing and print a shade the ROM does
//! not draw with that color (review rv227 F1, F2; rv232 F2).

use std::collections::BTreeSet;

use gbcli_protocol::{ColorShade, Rgb555, ShadeSource};
use serde::Serialize;

/// The grays a `shade` item names, by shade: ldh-ir's one definition
/// (`PaletteColor::parse` reads it too).
const GRAY_NAMES: [&str; 4] = ldh_ir::ast::GRAY_NAMES;

/// One color's shade and what decided it, as the listing prints it and
/// the json carries it: the color as the hardware shows it (which
/// truncates back to the RGB555 the rule decided, so a pasted line pins
/// it), the shade as its pin spells it, and the rule's name.
#[derive(Serialize)]
pub(crate) struct ShadeRow {
    pub color: String,
    pub shade: &'static str,
    pub rule: &'static str,
}

/// The colors a pin can move besides art: each hex entry of each palette
/// some `bg.pal` write names, as gbcli counts a color (RGB555). A palette
/// no write names is not in the ROM (module doc). A gray entry is left out
/// — its byte is its own shade (module doc).
pub(crate) fn palette_hexes(
    typed: &ldh_ir::ast::Program,
    lir: &ldh_ir::lir::Program,
) -> BTreeSet<Rgb555> {
    let written = written_palettes(lir);
    let mut hexes = BTreeSet::new();
    for asset in &typed.assets {
        if !written.contains(asset.name.as_str()) {
            continue;
        }
        let ldh_ir::ast::AssetData::Palette { colors } = &asset.data else {
            continue;
        };
        for color in colors {
            if let ldh_ir::ast::PaletteColor::Rgb([r, g, b]) = *color {
                hexes.insert(Rgb555::from_rgb888(r, g, b));
            }
        }
    }
    hexes
}

/// The names of the palettes some `bg.pal` write names: [`Op::BgPal`]'s
/// sites, the only writes that put a palette's byte in the ROM (ldh-gb's
/// `bg_pal::write` embeds it at the site; ldh-lower lists every declared
/// palette once code sets `bg.pal`, but only a site's does one reach the
/// ROM).
///
/// [`Op::BgPal`]: ldh_ir::lir::Op::BgPal
fn written_palettes(lir: &ldh_ir::lir::Program) -> BTreeSet<&str> {
    let mut written = BTreeSet::new();
    let blocks = lir
        .scripts
        .iter()
        .flat_map(|s| &s.blocks)
        .chain(lir.routines.iter().flat_map(|r| &r.blocks));
    for block in blocks {
        for op in &block.ops {
            if let ldh_ir::lir::Op::BgPal(i) = op
                && let Some(palette) = lir.palettes.get(*i)
            {
                written.insert(palette.name.as_str());
            }
        }
    }
    written
}

/// Every color a pin can move in the ROM, for `ldh build --json`: the
/// list, pinned colors marked, every time.
pub(crate) fn rows(shades: &[ColorShade], hexes: &BTreeSet<Rgb555>) -> Vec<ShadeRow> {
    shades
        .iter()
        .filter(|s| carried(s, hexes))
        .map(row)
        .collect()
}

/// The listing's block: the unpinned carried colors, only when the
/// stretched or nearest rule decided at least one of them; nothing
/// otherwise.
pub(crate) fn listing(shades: &[ColorShade], hexes: &BTreeSet<Rgb555>) -> String {
    let guessed = shades
        .iter()
        .filter(|s| carried(s, hexes))
        .any(|s| matches!(s.rule, ShadeSource::Stretched | ShadeSource::Nearest));
    if !guessed {
        return String::new();
    }
    let mut out = String::from("\nshades chosen automatically (pin any of these to keep it):");
    for s in shades
        .iter()
        .filter(|s| carried(s, hexes))
        .filter(|s| s.rule != ShadeSource::Pinned)
    {
        let r = row(s);
        out.push_str(&format!(
            "\n  shade {} {}   // {}",
            r.color, r.shade, r.rule
        ));
    }
    out.push('\n');
    out
}

/// Whether a pin can move the color's shade, so the listing and the json
/// carry it: it is art, or a palette's hex entry (module doc).
fn carried(s: &ColorShade, hexes: &BTreeSet<Rgb555>) -> bool {
    s.art || hexes.contains(&s.color)
}

/// One color as the listing prints it and the json carries it.
fn row(s: &ColorShade) -> ShadeRow {
    ShadeRow {
        color: ldh_assets::color_hex(s.color),
        shade: GRAY_NAMES[usize::from(s.shade.min(3))],
        rule: rule_name(s.rule),
    }
}

/// A rule's name as the listing and the json spell it.
fn rule_name(rule: ShadeSource) -> &'static str {
    match rule {
        ShadeSource::Pinned => "pinned",
        ShadeSource::Declared => "declared",
        ShadeSource::Known => "known",
        ShadeSource::Stretched => "stretched",
        ShadeSource::Nearest => "nearest",
    }
}
