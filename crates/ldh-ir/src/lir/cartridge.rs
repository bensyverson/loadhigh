//! The cartridge a lowered program builds for (06 ▸ Banking ▸ Two
//! cartridge layouts), which ldh-gb's header names.

use serde::{Deserialize, Serialize};

pub use ldh_target::RomLayout;

use crate::ast::Game;

/// The cartridge a program builds for (06 ▸ Banking; rulings ▸
/// Eighty-fourth round 6, Eighty-fifth round 1): the manifest's `rom:`
/// layout, and its `sram:`, the save RAM the header names, where it
/// declares one (a `rom: 32k` program never does: D-NO-SAVE-RAM).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cartridge {
    #[serde(with = "layout_spelling")]
    pub layout: RomLayout,
    /// Save RAM in bytes; None for a cartridge with none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub save_ram: Option<u32>,
}

impl Cartridge {
    /// The cartridge manifest `game` asks for: MBC5 with no save RAM
    /// where there is none.
    pub fn of(game: Option<&Game>) -> Self {
        Cartridge {
            layout: game.map(|g| g.rom).unwrap_or_default(),
            save_ram: game.and_then(|g| g.sram),
        }
    }

    /// MBC5 with no save RAM, what a manifest with neither setting gets.
    pub fn is_default(&self) -> bool {
        *self == Cartridge::default()
    }
}

/// A layout as JSON: `rom:`'s spelling, or `mbc5` for the default, which
/// has none.
mod layout_spelling {
    use serde::{Deserialize, Deserializer, Serializer};

    use super::RomLayout;

    const DEFAULT: &str = "mbc5";

    pub fn serialize<S: Serializer>(l: &RomLayout, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(l.spelling().unwrap_or(DEFAULT))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<RomLayout, D::Error> {
        let text = String::deserialize(d)?;
        match text.as_str() {
            DEFAULT => Ok(RomLayout::Mbc5),
            t => RomLayout::from_spelling(t)
                .ok_or_else(|| serde::de::Error::custom(format!("no cartridge layout `{t}`"))),
        }
    }
}
