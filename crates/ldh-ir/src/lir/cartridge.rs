//! The cartridge a lowered program builds for (06 ▸ Banking ▸ Two
//! cartridge layouts), which ldh-gb's header names.

use serde::{Deserialize, Serialize};

pub use ldh_target::RomLayout;

use crate::ast::{Game, TITLE_MAX};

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
    /// The header's title, [`Game::header_title`]'s; empty for a program
    /// with no `game`.
    #[serde(default, skip_serializing_if = "Title::is_empty")]
    pub title: Title,
}

/// The header's title bytes, `$0134` on, zeros past the text: printable
/// ASCII, which D-TITLE holds `title:` to and a name is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub struct Title([u8; TITLE_MAX]);

impl Title {
    pub fn bytes(self) -> [u8; TITLE_MAX] {
        self.0
    }

    fn is_empty(&self) -> bool {
        *self == Title::default()
    }
}

impl From<String> for Title {
    /// `text`'s first [`TITLE_MAX`] bytes.
    fn from(text: String) -> Self {
        let mut out = [0; TITLE_MAX];
        for (to, from) in out.iter_mut().zip(text.bytes()) {
            *to = from;
        }
        Title(out)
    }
}

impl From<Title> for String {
    fn from(title: Title) -> Self {
        let text = title.0.iter().take_while(|&&b| b != 0);
        text.map(|&b| char::from(b)).collect()
    }
}

impl Cartridge {
    /// The cartridge manifest `game` asks for: MBC5 with no save RAM
    /// where there is none.
    pub fn of(game: Option<&Game>) -> Self {
        Cartridge {
            layout: game.map(|g| g.rom).unwrap_or_default(),
            save_ram: game.and_then(|g| g.sram),
            title: game.map(|g| g.header_title().into()).unwrap_or_default(),
        }
    }

    /// MBC5 with no save RAM and no title, what a program with no `game`
    /// gets.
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
