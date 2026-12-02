//! `MusicSilence`: the writes the ROM's runtime (not the driver) makes when a
//! song ends or another replaces it (`crates/ldh-gb/src/music.rs`).

use crate::Write;
use crate::driver::Driver;

/// Each voice's level register and its start register: what a silenced voice
/// gets (the wave is only turned down, so its start register goes unwritten).
const VOICES: [(u16, u16); 4] = [
    (0xFF12, 0xFF14),
    (0xFF17, 0xFF19),
    (0xFF1C, 0xFF1E),
    (0xFF21, 0xFF23),
];

/// The writes that silence each voice `mask` leaves to the song (bit `n`
/// clear for voice `n + 1`): its level to 0 and a restart, the wave channel's
/// level to 0 alone. A scene's or a running effect's voices are theirs, so
/// the mask holds them back.
pub fn silence(mask: u8) -> Vec<Write> {
    let mut writes = Vec::new();
    for (voice, &(level, start)) in VOICES.iter().enumerate() {
        if mask >> voice & 1 != 0 {
            continue;
        }
        if voice == 2 {
            writes.push((level, 0x00));
        } else {
            writes.push((level, 0x08));
            writes.push((start, 0x80));
        }
    }
    writes
}

impl Driver {
    /// [`silence`], the shadow following the writes.
    pub fn silence(&mut self, mask: u8) -> Vec<Write> {
        let writes = silence(mask);
        for &(address, value) in &writes {
            self.hw.set(address, value);
        }
        writes
    }
}
