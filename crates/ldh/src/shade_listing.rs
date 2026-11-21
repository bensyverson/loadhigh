//! `ldh build`'s shade listing (the shade table ▸ 4, question 993):
//! after the build's own summary, the unpinned art colors the project's
//! rule had to guess as lines an author pastes back as `shade` pins, each
//! with what decided it — but only when the stretched or nearest rule
//! decided something, for a game drawn in one known palette, or under a
//! `dmg` line, has made its choice by drawing in it. `ldh build --json`
//! carries every art color the rule decided, the pins marked, so an agent
//! can always read the shades its ROM draws.
//!
//! A color only a named palette names is no art color: the build discards
//! the rule's answer for a palette gray (a gray entry is its shade,
//! ldh-assets shade_table.rs ▸ `byte_of`), so listing it would advise a pin
//! that changes nothing and print a shade the ROM does not draw with it
//! (review rv227 F1, F2). gbcli marks each color's art use
//! (`ColorShade::art`, protocol 11), and the listing and the json carry
//! those alone.

use gbcli_protocol::{ColorShade, ShadeSource};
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

/// Every art color the rule decided, for `ldh build --json`: the full
/// list, pinned colors marked, every time. A color only a palette names is
/// left out: the byte a palette builds discards its answer (module doc).
pub(crate) fn rows(shades: &[ColorShade]) -> Vec<ShadeRow> {
    shades
        .iter()
        .filter(|s| s.art)
        .map(|s| ShadeRow {
            color: ldh_assets::color_hex(s.color),
            shade: GRAY_NAMES[usize::from(s.shade.min(3))],
            rule: rule_name(s.rule),
        })
        .collect()
}

/// The listing's block: the unpinned art colors, only when the stretched
/// or nearest rule decided at least one of them; nothing otherwise.
pub(crate) fn listing(shades: &[ColorShade]) -> String {
    let art = || shades.iter().filter(|s| s.art);
    let guessed = art().any(|s| matches!(s.rule, ShadeSource::Stretched | ShadeSource::Nearest));
    if !guessed {
        return String::new();
    }
    let mut out = String::from("\nshades chosen automatically (pin any of these to keep it):");
    for s in art().filter(|s| s.rule != ShadeSource::Pinned) {
        let color = ldh_assets::color_hex(s.color);
        let shade = GRAY_NAMES[usize::from(s.shade.min(3))];
        out.push_str(&format!(
            "\n  shade {color} {shade}   // {}",
            rule_name(s.rule)
        ));
    }
    out.push('\n');
    out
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
