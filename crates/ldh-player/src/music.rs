//! Songs for a host: the song driver run once a tick, beside the effects.
//!
//! The interpreter reports each tick's `music` statements and voice mask;
//! this feeds them to ldh-music's [`Runtime`], tells it the effects' own
//! register writes (the driver reads some back and shares NR50/NR51 with
//! them), and takes the driver's writes for the tick's frame. The caller
//! puts them after the effects' own, the order of the ROM's VBlank handler
//! (the sound step, 5a, then the driver, 6; the last writer wins).
//!
//! Not modeled: the ROM also ticks the driver from the timer while a scene
//! start has the display off, so past one the ROM's song runs a few ticks
//! ahead of this one (project/2026-12-01-music-wire.md).

use ldh_interp::{Interp, MusicEvent};
use ldh_ir::lir::SongArt;
use ldh_music::{Runtime, Song};

/// NR51, the pan, which the driver reads back.
const NR51: u16 = 0xFF25;

/// What the DMG's boot ROM leaves in NR51, which a program that never
/// reaches std.sound keeps (the ROM writes no mix then).
const BOOT_NR51: u8 = 0xF3;

/// The song driver and what stopped it, if anything.
pub struct Music {
    /// `None` once a fault ended the songs, or when none could be read.
    runtime: Option<Runtime>,
    /// The songs' names in handle order, for the error text.
    names: Vec<String>,
    error: Option<String>,
}

impl Music {
    /// A driver over `songs`, handles numbered from 1 in their order, for a
    /// program that does (`sound_init`) or does not use std.sound. A blob
    /// that is no song, or one the port refuses, is no music at all: the
    /// error names it.
    pub fn new(songs: &[SongArt], sound_init: bool) -> Self {
        let mut parsed = Vec::with_capacity(songs.len());
        for art in songs {
            match Song::from_blob(&art.blob) {
                Ok(song) => parsed.push(song),
                Err(e) => {
                    return Music {
                        runtime: None,
                        names: Vec::new(),
                        error: Some(format!("song {} cannot be played: {e}", art.name)),
                    };
                }
            }
        }
        let mut runtime = Runtime::new(parsed);
        if !sound_init {
            runtime.observe(NR51, BOOT_NR51);
        }
        Music {
            runtime: Some(runtime),
            names: songs.iter().map(|s| s.name.clone()).collect(),
            error: None,
        }
    }

    /// Why the songs are not playing, if they are not.
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// The tick `interp` just ran: its statements and mask to the driver,
    /// its effect writes to the driver's shadow, and the driver's writes for
    /// the frame that takes it. A fault stops the songs: the frame then
    /// holds the silence that ends the voices the song held, and the fault
    /// is [`Music::error`].
    pub fn tick(&mut self, interp: &Interp<'_>) -> Vec<(u16, u8)> {
        let Some(runtime) = &mut self.runtime else {
            return Vec::new();
        };
        for event in interp.music_events() {
            match *event {
                MusicEvent::Play(song) => runtime.play(song),
                MusicEvent::Pause => runtime.pause(),
                MusicEvent::Rewind => runtime.rewind(),
                MusicEvent::Stop => runtime.stop(),
            }
        }
        let mask = interp.voice_mask();
        runtime.end_tick(mask);
        for &(address, value) in interp.sound_writes() {
            runtime.observe(address, value);
        }
        match runtime.frame() {
            Ok(writes) => writes,
            Err(fault) => {
                let (song, _) = runtime.current();
                let name = song
                    .checked_sub(1)
                    .and_then(|i| self.names.get(i))
                    .map_or("a song", String::as_str);
                self.error = Some(format!("song {name} stopped: {fault}"));
                runtime.stop();
                runtime.end_tick(mask);
                let silence = runtime.frame().unwrap_or_default();
                self.runtime = None;
                silence
            }
        }
    }
}
