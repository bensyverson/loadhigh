//! A game as the page holds it: opened from files, fed keys and time,
//! read back as text and RGBA. No decision lives here that ldh-player does
//! not already make; this is the page's vocabulary over [`Live`].

use core::time::Duration;

use ldh_ir::lir::SongArt;
use ldh_player::{KEY_MAP, Key, Live, rgba};

use crate::files::Files;
use crate::setup;

/// An opened game: running, or refused with the reasons.
pub struct Game {
    /// `None` until a start succeeds, and again once the run ends.
    live: Option<Live<'static>>,
    /// The game's songs with their packed blobs, in declaration order, for
    /// the player that will play them; empty for a game that did not start.
    songs: Vec<SongArt>,
    diagnostics: String,
    error: String,
    /// Why the music is not playing (a song the player cannot play, or the
    /// driver's fault); empty while it is. The game plays on without it.
    music_error: String,
    /// The last completed frame as RGBA, empty before the first.
    frame: Vec<u8>,
}

/// The key a code stands for: its place in [`KEY_MAP`] (Up, Down, Left,
/// Right, X, Z, Enter, Backspace), which a page's key table is written to.
pub fn key_from_code(code: u32) -> Option<Key> {
    KEY_MAP.get(code as usize).map(|(key, _)| *key)
}

/// The code of `key`, as [`key_from_code`] reads it.
pub fn key_code(key: Key) -> u32 {
    KEY_MAP
        .iter()
        .position(|(k, _)| *k == key)
        .map_or(u32::MAX, |i| i as u32)
}

impl Game {
    /// Checks and starts the game in `files`. A game that does not check,
    /// or cannot start, is a `Game` that is not running, with its
    /// diagnostics and error to show.
    pub fn open(files: &Files) -> Game {
        let mut files = files.clone();
        match setup::start(&mut files) {
            Ok(started) => Game {
                music_error: started.live.music_error().unwrap_or_default().to_owned(),
                live: Some(started.live),
                songs: started.songs,
                diagnostics: started.diagnostics,
                error: String::new(),
                frame: Vec::new(),
            },
            Err(refusal) => Game {
                live: None,
                songs: Vec::new(),
                diagnostics: refusal.diagnostics,
                error: refusal.error,
                music_error: String::new(),
                frame: Vec::new(),
            },
        }
    }

    /// The game's songs in declaration order, each with the packed blob
    /// ldh-music reads, converted in the browser's own wasm.
    pub fn songs(&self) -> &[SongArt] {
        &self.songs
    }

    /// Why the music is not playing, or empty while it is: a song the
    /// player cannot play, or the driver's fault, which stopped the songs.
    /// The game and its sound effects play on.
    pub fn music_error(&self) -> &str {
        &self.music_error
    }

    pub fn running(&self) -> bool {
        self.live.is_some()
    }

    /// The check's diagnostics (warnings too), one per line.
    pub fn diagnostics(&self) -> &str {
        &self.diagnostics
    }

    /// Why the game is not running, or empty.
    pub fn error(&self) -> &str {
        &self.error
    }

    /// A key goes down or up; a code with no key is ignored.
    pub fn key(&mut self, code: u32, down: bool) {
        if let (Some(live), Some(key)) = (&mut self.live, key_from_code(code)) {
            live.key(key, down);
        }
    }

    /// The host's clock moved `ms` milliseconds: runs the ticks due and
    /// returns whether a new frame is ready. A time that is not a finite
    /// non-negative number is no time. A run error ends the run, with the
    /// last frame kept and the error to read.
    pub fn update_ms(&mut self, ms: f64) -> bool {
        let Some(live) = &mut self.live else {
            return false;
        };
        let Ok(elapsed) = Duration::try_from_secs_f64(ms / 1000.0) else {
            return false;
        };
        let result = live.update(elapsed);
        if let Some(why) = live.music_error()
            && why != self.music_error
        {
            self.music_error = why.to_owned();
        }
        match result {
            Ok(Some(fb)) => {
                self.frame = rgba(&fb);
                true
            }
            Ok(None) => false,
            Err(e) => {
                self.error = format!("the game stopped: {e}");
                self.live = None;
                false
            }
        }
    }

    /// The last completed frame, 160 by 144 opaque RGBA; empty before one.
    pub fn frame(&self) -> &[u8] {
        &self.frame
    }

    /// The sound the last update rendered: interleaved left and right
    /// 16-bit samples at the rate in force, one video frame's worth for
    /// each tick that update ran (a late page's catch-up included), empty
    /// when no tick was due or the game is not running.
    pub fn pcm(&self) -> &[i16] {
        self.live.as_ref().map_or(&[], Live::pcm)
    }

    /// Renders sound at the page's device rate from now on, whenever it
    /// learns it. False for a game that is not running or a rate outside
    /// `ldh_player::MIN_SAMPLE_RATE..=MAX_SAMPLE_RATE`.
    pub fn set_sound_rate(&mut self, hz: u32) -> bool {
        self.live.as_mut().is_some_and(|l| l.set_sound_rate(hz))
    }

    /// The ticks run so far.
    pub fn ticks(&self) -> u32 {
        self.live.as_ref().map_or(0, Live::ticks)
    }
}
