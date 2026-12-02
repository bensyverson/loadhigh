//! hUGEDriver's per-frame logic in Rust: a packed song in, the sound-register
//! writes the ROM's driver makes out.
//!
//! On the ROM a song is played by hUGEDriver, Z80 code run once a frame
//! (`crates/ldh-gb/src/hugedriver/hUGEDriver.asm`, hUGETracker 1.0.11's, which
//! this crate follows routine by routine). A player has no Z80, so [`Driver`]
//! does what the driver does and returns the `(address, value)` register
//! writes of each tick, in order, for `ldh-apu` to play. Both sides are
//! register writes, so the port is held to the ROM's decoded register log by
//! exact equality (tests/it/, and `crates/ldh/tests/it/music_port.rs` against
//! a live ROM).
//!
//! The song is [`Song`], gbcli's packed blob (`SongAsm::blob`): the bytes the
//! ROM's driver reads, every pointer an offset from the blob's first byte.
//! The driver reads some registers back (`NR12`, `NR43`, `NR51`, ...), so
//! the model keeps a shadow of them, with the DMG's read masks, starting from
//! the boot ROM's values and a LoadHigh ROM's sound init
//! ([`ROM_INIT_WRITES`]; a ROM with no sound init keeps NR51 at 0xF3, which a
//! host says with [`Driver::observe`]). A host that writes the same registers
//! (sound effects, a scene's pan) tells the shadow the same way.
//!
//! Two layers. [`Driver`] is `hUGE_init` and `hUGE_dosound`: [`Driver::tick`]
//! with the mute mask is one frame's writes. [`Runtime`] is what the ROM's
//! runtime does around it (`crates/ldh-gb/src/music.rs`): the `music`
//! statements (`play`, `pause`, `rewind`, `stop`), the handoff at a tick's end
//! ([`Runtime::end_tick`], with the scene's voices), and the VBlank frame
//! ([`Runtime::frame`]) that silences a song that ended or was replaced and
//! ticks the driver while the song plays, so `music stop`, replace and rewind
//! write what the ROM writes.
//!
//! What it refuses, by name: a song whose `6xy` routine holds code
//! ([`SongError::Routine`]), since a port cannot run Z80; and, while ticking,
//! the two things the ROM's driver does undefined (a `3xy` or `7xy` in a
//! subpattern; a note whose period lies past the note table, where the ROM
//! reads bytes that depend on its build) as [`Fault`]. A host that knows
//! those bytes can give them ([`Driver::set_table_tail`]).
//!
//! Not modeled: the ROM's timer-ticked driver (a display-off tick, or a
//! song that asks for the timer, which `ldh-assets` refuses), and reads past
//! the end of the blob, which are 0.
//!
//! A core crate: no I/O, no clock, no threads, so it builds for
//! `wasm32-unknown-unknown`.

// The I/O lints: clippy.toml lists the std I/O surface, and forbid keeps any
// inner allow from switching them off (crates/ldh/tests/core_crates_do_no_io/).
#![forbid(
    clippy::print_stdout,
    clippy::print_stderr,
    clippy::dbg_macro,
    clippy::disallowed_methods,
    clippy::disallowed_types
)]

mod channel;
mod driver;
mod effects;
mod hardware;
mod notes;
mod runtime;
mod silence;
mod song;
mod table;

pub use driver::{Driver, Fault};
pub use hardware::{NR50, NR51, ROM_INIT_WRITES};
pub use notes::NOTE_TABLE;
pub use runtime::{Runtime, State};
pub use silence::silence;
pub use song::{Song, SongError};

/// One sound-register write: the address and the byte.
pub type Write = (u16, u8);
