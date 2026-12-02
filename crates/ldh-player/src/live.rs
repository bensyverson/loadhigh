//! The frame loop a host calls: keys and elapsed time in, frames out.

use core::time::Duration;

use ldh_interp::{Framebuffer, RunError};
use ldh_ir::Button;
use ldh_ir::lir::SongArt;

use crate::keys::Key;
use crate::pacing::Pacer;
use crate::pad::Pad;
use crate::player::Player;

/// A player with a pad and a pacer: one call per host frame.
///
/// The host owns the clock, the keys and the screen; it calls
/// [`Live::key`] as keys change and [`Live::update`] with the time since
/// its last call, and draws what comes back. Nothing here sleeps or reads
/// a clock, so a browser's animation frame and a native window's loop
/// drive it the same way.
pub struct Live<'a> {
    player: Player<'a>,
    pad: Pad,
    pacer: Pacer,
}

impl<'a> Live<'a> {
    pub fn new(player: Player<'a>) -> Self {
        Live {
            player,
            pad: Pad::new(),
            pacer: Pacer::new(),
        }
    }

    /// The same loop rendering each tick's sound at `sample_rate`; call it
    /// before the first update.
    pub fn with_audio(mut self, sample_rate: u32) -> Self {
        self.player = self.player.with_audio(sample_rate);
        self
    }

    /// The same loop playing `songs` (the program's, in declaration order)
    /// beside the effects; call it after [`Live::with_audio`] and before the
    /// first update.
    pub fn with_songs(mut self, songs: &[SongArt]) -> Self {
        self.player = self.player.with_songs(songs);
        self
    }

    /// Everything the last tick wrote to the sound registers, in the order
    /// the APU took it: the effects' writes, then the song's.
    pub fn tick_writes(&self) -> &[(u16, u8)] {
        self.player.tick_writes()
    }

    /// The song driver's share of [`Live::tick_writes`].
    pub fn song_writes(&self) -> &[(u16, u8)] {
        self.player.song_writes()
    }

    /// Why the songs are not playing, if they are not: a song that cannot be
    /// played, or the driver's fault, which stopped them. The game plays on.
    pub fn music_error(&self) -> Option<&str> {
        self.player.music_error()
    }

    /// The samples the last update rendered, interleaved left and right at
    /// the audio rate: every tick that update ran, none when no tick was
    /// due. Empty without audio.
    pub fn pcm(&self) -> &[i16] {
        self.player.pcm()
    }

    /// Renders at `sample_rate` from now on, in the state a run at that
    /// rate would be in; false with no audio or a rate out of range.
    pub fn set_sound_rate(&mut self, sample_rate: u32) -> bool {
        self.player.set_sample_rate(sample_rate)
    }

    /// A key goes down or comes up.
    pub fn key(&mut self, key: Key, down: bool) {
        let button = key.button();
        if down {
            self.pad.press(button);
        } else {
            self.pad.release(button);
        }
    }

    /// What the pad holds now.
    pub fn held(&self) -> Vec<Button> {
        self.pad.held()
    }

    /// The host's clock moved on by `elapsed`: runs the ticks that are due
    /// and returns the frame they completed, or `None` when none was due.
    /// An error is the run's end; the ticks before it ran.
    pub fn update(&mut self, elapsed: Duration) -> Result<Option<Framebuffer>, RunError> {
        let due = self.pacer.advance(elapsed);
        if due == 0 {
            self.player.clear_pcm();
            return Ok(None);
        }
        self.player.step(due, &self.pad.held()).map(Some)
    }

    /// How long the host may sleep before the next update is due.
    pub fn wait(&self) -> Duration {
        self.pacer.until_next()
    }

    /// The ticks run so far.
    pub fn ticks(&self) -> u32 {
        self.player.ticks()
    }
}
