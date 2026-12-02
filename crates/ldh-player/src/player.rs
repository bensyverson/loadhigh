//! The running game, stepped by ticks and drawn once a step.

use ldh_interp::{Art, Framebuffer, Interp, RunError};
use ldh_ir::Button;

/// An interpreter and the art its frames draw from.
///
/// A step draws after its last tick only, so a host showing the result
/// never shows half of one (a catch-up of several ticks is one frame).
pub struct Player<'a> {
    interp: Interp<'a>,
    art: Art,
}

impl<'a> Player<'a> {
    /// `interp` as started (power-on done, placement set by the host), and
    /// the art its frames draw from.
    pub fn new(interp: Interp<'a>, art: Art) -> Self {
        Player { interp, art }
    }

    /// Runs `ticks` ticks with `held` held through all of them, then draws
    /// the frame they completed. An error is the run's end: the ticks
    /// before it ran, and the host decides what to show.
    pub fn step(&mut self, ticks: u32, held: &[Button]) -> Result<Framebuffer, RunError> {
        for _ in 0..ticks {
            self.interp.tick(held)?;
        }
        Ok(self.interp.frame(&self.art))
    }

    /// The ticks run so far.
    pub fn ticks(&self) -> u32 {
        self.interp.ticks()
    }
}
