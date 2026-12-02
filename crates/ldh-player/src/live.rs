//! The frame loop a host calls: keys and elapsed time in, frames out.

use core::time::Duration;

use ldh_interp::{Framebuffer, RunError};
use ldh_ir::Button;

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
