//! The sound service a lowered program reaches.

use serde::{Deserialize, Serialize};

/// The sound service on the ROM (04 §7a; 06 ▸ Interrupts step 5a;
/// patterns.md Errata 48): where std.sound's image is, which the
/// hardware layer's handoff and sound step read, and the effect player.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sound {
    /// `image`'s 18 bytes, `cells`' 16, `pending`'s 4 marks, and the
    /// bytes `fresh`, `mix_master` and `mix_pan`.
    pub image: u16,
    pub cells: u16,
    pub pending: u16,
    pub fresh: u16,
    pub master: u16,
    pub pan: u16,
    /// The effect player, an index of [`Program::routines`], when the
    /// program declares an inline tone: called as each tick publishes,
    /// before the marks move to the latch (04 §7a ▸ An inline tone).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effects: Option<usize>,
}
