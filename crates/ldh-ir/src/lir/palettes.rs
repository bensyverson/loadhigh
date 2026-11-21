//! The palettes `bg.pal` sets (04 §7 ▸ The background's palette): each
//! one's BGP byte, which gbcli answers by the project's shade rule (09 ▸
//! Palettes) and a host hands the lowering, so the lowering reads no art.

use serde::{Deserialize, Serialize};

/// A declared palette's BGP byte as a host hands it to the lowering
/// (gbcli's `DmgPalette`, made by the host so the lowering stays free of
/// gbcli's types).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaletteArt {
    /// The declaration's name.
    pub name: String,
    pub byte: u8,
}

/// One declared palette as lowered, [`super::Op::BgPal`]'s index: its
/// name and its BGP byte, None where the host gave none (ldh-gb refuses
/// to emit a write of it).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Palette {
    pub name: String,
    pub byte: Option<u8>,
}
