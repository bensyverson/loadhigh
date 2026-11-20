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
    /// The scene-start stops, an index of [`Program::routines`], when a
    /// scene owns a voice (04 §7a ▸ At a scene's start): called at every
    /// scene start once `wScene` holds the new scene.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voices: Option<usize>,
    /// Some scene owns the wave voice, the only way a program reaches its
    /// samples (`shape`) and its strikes, so the sound step loads, heals
    /// and keeps the wave's idle account (05 ▸ The sound step).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub wave: bool,
}

impl Sound {
    /// The routines the hardware layer calls, which no code calls: the
    /// effect player and the scene-start stops.
    pub fn called_by_hardware(&self) -> impl Iterator<Item = usize> {
        self.effects.into_iter().chain(self.voices)
    }
}
