//! The running game, stepped by ticks and drawn once a step.

use ldh_interp::{Art, Framebuffer, Interp, RunError};
use ldh_ir::Button;

use crate::audio::Audio;

/// An interpreter and the art its frames draw from.
///
/// A step draws after its last tick only, so a host showing the result
/// never shows half of one (a catch-up of several ticks is one frame).
pub struct Player<'a> {
    interp: Interp<'a>,
    art: Art,
    /// Sound, when the host asked for it (see [`Player::with_audio`]).
    audio: Option<Audio>,
}

impl<'a> Player<'a> {
    /// `interp` as started (power-on done, placement set by the host), and
    /// the art its frames draw from. It renders no sound.
    pub fn new(interp: Interp<'a>, art: Art) -> Self {
        Player {
            interp,
            art,
            audio: None,
        }
    }

    /// The same player rendering each tick's sound at `sample_rate`. Call
    /// it before the first step: a model started later has not heard the
    /// ticks before.
    pub fn with_audio(mut self, sample_rate: u32) -> Self {
        self.audio = Some(Audio::new(sample_rate));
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
                audio.tick(self.interp.sound_writes());
            }
        }
        Ok(self.interp.frame(&self.art))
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
