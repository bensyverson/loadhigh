//! The ROM runtime's half of music (`crates/ldh-gb/src/music.rs`): the
//! `music` statements' state, the handoff at a tick's end, and what a frame
//! does with them (silence a song that ended or was replaced, tick the driver
//! while the song plays). The driver is [`Driver`]; this is what makes
//! `music stop`, replace and rewind write what the ROM writes.
//!
//! A host calls, per tick, the statements the program ran (`play`, `pause`,
//! `rewind`, `stop`, in order), then [`Runtime::end_tick`] with the voices
//! the scene and any running effect hold, then [`Runtime::frame`] for the
//! VBlank that takes the tick's frame.

use std::collections::BTreeMap;

use crate::Write;
use crate::driver::{Driver, Fault};
use crate::song::Song;

/// Whether the current song plays (`wMusicState`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Stopped,
    Playing,
    Paused,
}

/// The `music` statements' state and the driver they start.
#[derive(Clone, Debug)]
pub struct Runtime {
    songs: Vec<Song>,
    driver: Option<Driver>,
    /// The current song, from 1; 0 for none (`wMusicSong`).
    song: usize,
    state: State,
    /// The driver must start the current song from its beginning (`wMusicReq`).
    request: bool,
    /// The song the driver holds, from 1; 0 for none (`wMusSong`).
    held: usize,
    /// The state the handoff last published (`wMusState`).
    published: State,
    /// The mute mask the handoff last published (`wMusMask`).
    mask: u8,
    /// A song the driver held ended or was replaced: silence its voices at
    /// the next frame (`wMusKill`).
    kill: bool,
    /// What the program wrote to the sound registers itself, by address,
    /// for a driver that does not exist yet.
    observed: BTreeMap<u16, u8>,
    /// See [`Driver::set_table_tail`].
    tail: Vec<u8>,
}

impl Runtime {
    /// A runtime with no song current, over `songs` (a song's handle is its
    /// index here plus one).
    pub fn new(songs: Vec<Song>) -> Runtime {
        Runtime {
            songs,
            driver: None,
            song: 0,
            state: State::Stopped,
            request: false,
            held: 0,
            published: State::Stopped,
            mask: 0,
            kill: false,
            observed: BTreeMap::new(),
            tail: Vec::new(),
        }
    }

    /// `music NAME`: the current song continues, playing or paused; any
    /// other replaces it and starts over. Song 0 (a zero handle) or one the
    /// runtime has not got changes nothing.
    pub fn play(&mut self, song: usize) {
        if song == 0 || song > self.songs.len() {
            return;
        }
        let replaced = song != self.song;
        self.song = song;
        self.state = State::Playing;
        self.request |= replaced;
    }

    /// `music pause`.
    pub fn pause(&mut self) {
        if self.song != 0 {
            self.state = State::Paused;
        }
    }

    /// `music rewind`: the current song starts over, in the state it is in.
    pub fn rewind(&mut self) {
        if self.song != 0 {
            self.request = true;
        }
    }

    /// `music stop`.
    pub fn stop(&mut self) {
        self.song = 0;
        self.state = State::Stopped;
        self.request = false;
    }

    /// The current song and its state, as the trace's `music` record has them.
    pub fn current(&self) -> (usize, State) {
        (self.song, self.state)
    }

    /// `MusicPublish`, as a tick ends: `mask` (the scene's voices, and pulse
    /// two while an inline tone sounds) goes to the driver, a start the
    /// statements asked for is made, and a stopped song the driver held is
    /// marked to be silenced.
    pub fn end_tick(&mut self, mask: u8) {
        self.mask = mask;
        if self.request {
            self.request = false;
            self.start();
        }
        self.published = self.state;
        if self.state == State::Stopped && self.held != 0 {
            self.held = 0;
            self.kill = true;
        }
    }

    /// `MusicStart`: the driver takes the current song from its beginning; a
    /// song it held is silenced at the frame.
    fn start(&mut self) {
        if self.held != 0 {
            self.kill = true;
        }
        self.held = self.song;
        let song = self.songs[self.song - 1].clone();
        match &mut self.driver {
            Some(driver) => driver.load(song),
            None => {
                let mut driver = Driver::new(song);
                driver.set_table_tail(&self.tail);
                for (&address, &value) in &self.observed {
                    driver.observe(address, value);
                }
                self.driver = Some(driver);
            }
        }
    }

    /// The VBlank that takes the published tick's frame: `MusicTake`'s
    /// silence of a song that ended, then `MusicTick`'s one driver tick if
    /// the song plays. The writes, in order.
    pub fn frame(&mut self) -> Result<Vec<Write>, Fault> {
        let mut writes = Vec::new();
        let Some(driver) = &mut self.driver else {
            return Ok(writes);
        };
        if self.kill {
            self.kill = false;
            writes.extend(driver.silence(self.mask));
        }
        if self.published == State::Playing && self.held != 0 {
            writes.extend(driver.tick(self.mask)?);
        }
        Ok(writes)
    }

    /// See [`Driver::set_table_tail`].
    pub fn set_table_tail(&mut self, tail: &[u8]) {
        self.tail = tail.to_vec();
        if let Some(driver) = &mut self.driver {
            driver.set_table_tail(tail);
        }
    }

    /// Tells the driver's register shadow that the program wrote `value` to
    /// `address` itself (a sound effect, a pan), since the driver reads some
    /// registers back.
    pub fn observe(&mut self, address: u16, value: u8) {
        self.observed.insert(address, value);
        if let Some(driver) = &mut self.driver {
            driver.observe(address, value);
        }
    }
}
