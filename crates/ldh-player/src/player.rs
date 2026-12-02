//! The running game, stepped by ticks and drawn once a step.

use ldh_interp::{Art, Framebuffer, Interp, RunError};
use ldh_ir::Button;
use ldh_ir::lir::SongArt;

use crate::audio::Audio;
use crate::music::Music;

/// An interpreter and the art its frames draw from.
///
/// A step draws after its last tick only, so a host showing the result
/// never shows half of one (a catch-up of several ticks is one frame).
pub struct Player<'a> {
    interp: Interp<'a>,
    art: Art,
    /// Sound, when the host asked for it (see [`Player::with_audio`]).
    audio: Option<Audio>,
    /// The song driver, when the host gave songs (see [`Player::with_songs`]).
    music: Option<Music>,
    /// The last tick's writes to the APU, and the song's share of them.
    writes: Vec<(u16, u8)>,
    song: Vec<(u16, u8)>,
}

impl<'a> Player<'a> {
    /// `interp` as started (power-on done, placement set by the host), and
    /// the art its frames draw from. It renders no sound.
    pub fn new(interp: Interp<'a>, art: Art) -> Self {
        Player {
            interp,
            art,
            audio: None,
            music: None,
            writes: Vec::new(),
            song: Vec::new(),
        }
    }

    /// The same player rendering each tick's sound at `sample_rate`. Call
    /// it before the first step: a model started later has not heard the
    /// ticks before.
    pub fn with_audio(mut self, sample_rate: u32) -> Self {
        let audio = Audio::new(sample_rate);
        // The ROM writes the mix at start-up only for a program that uses
        // std.sound.
        self.audio = Some(if self.interp.has_sound() {
            audio
        } else {
            audio.without_rom_init()
        });
        self
    }

    /// The same player playing the program's `songs`, in declaration order
    /// (a song's handle is its place here plus one), each as the packed blob
    /// ldh-music reads. Call it after [`Player::with_audio`] and before the
    /// first step; without audio there is nothing to play them through. A
    /// blob that cannot be played leaves the game without music and says so
    /// in [`Player::music_error`].
    pub fn with_songs(mut self, songs: &[SongArt]) -> Self {
        if self.audio.is_some() && !songs.is_empty() {
            self.music = Some(Music::new(songs, self.interp.has_sound()));
        }
        self
    }

    /// Runs `ticks` ticks with `held` held through all of them, then draws
    /// the frame they completed; with audio on, each tick's sound is
    /// rendered as it runs (so a catch-up's ticks all sound). An error is
    /// the run's end: the ticks before it ran, and the host decides what to
    /// show.
    pub fn step(&mut self, ticks: u32, held: &[Button]) -> Result<Framebuffer, RunError> {
        self.clear_pcm();
        for _ in 0..ticks {
            self.interp.tick(held)?;
            if let Some(audio) = &mut self.audio {
                // The sound step's writes, then the driver's: the ROM's
                // order, the last writer winning.
                self.song = self
                    .music
                    .as_mut()
                    .map_or_else(Vec::new, |m| m.tick(&self.interp));
                self.writes.clear();
                self.writes.extend_from_slice(self.interp.sound_writes());
                self.writes.extend_from_slice(&self.song);
                audio.tick(&self.writes);
            }
        }
        Ok(self.interp.frame(&self.art))
    }

    /// Everything the last tick wrote to the sound registers, in the order
    /// the APU took it: the effects' writes, then the song's.
    pub fn tick_writes(&self) -> &[(u16, u8)] {
        &self.writes
    }

    /// The song driver's share of [`Player::tick_writes`].
    pub fn song_writes(&self) -> &[(u16, u8)] {
        &self.song
    }

    /// Why the songs are not playing: a song that cannot be played, or the
    /// driver's fault, which stopped them.
    pub fn music_error(&self) -> Option<&str> {
        self.music.as_ref().and_then(Music::error)
    }

    /// The samples the last step rendered, interleaved left and right;
    /// empty without audio.
    pub fn pcm(&self) -> &[i16] {
        self.audio.as_ref().map_or(&[], Audio::pcm)
    }

    /// Forgets the samples taken so far (a step does this itself).
    pub fn clear_pcm(&mut self) {
        if let Some(audio) = &mut self.audio {
            audio.clear();
        }
    }

    /// Renders at `sample_rate` from now on; false when there is no audio
    /// or the rate is out of range (see [`Audio::set_sample_rate`]).
    pub fn set_sample_rate(&mut self, sample_rate: u32) -> bool {
        self.audio
            .as_mut()
            .is_some_and(|a| a.set_sample_rate(sample_rate))
    }

    /// The ticks run so far.
    pub fn ticks(&self) -> u32 {
        self.interp.ticks()
    }
}
