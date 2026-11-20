//! Raster bands on the cartridge (04 §7 ▸ Raster bands; 06 ▸ Interrupts ▸
//! STAT handler): each scene's schedule, cut at every range boundary of
//! every band it names, and the routine phase 6 runs to fill the bands'
//! pages.

use serde::{Deserialize, Serialize};

/// The two scroll registers a band can move (edition 1's `scroll.x` and
/// `scroll.y`; `show` is not built on the cartridge).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Axis {
    X,
    Y,
}

/// Where one axis's value comes from over a stretch.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    /// No band names these lines: the camera's scroll (0 without one).
    Camera,
    /// One value for the whole stretch: the page's byte at its first line.
    Fixed,
    /// A value per line: the page's byte at each line.
    Lines,
}

/// The lines `first..end` of a scene's schedule, where neither axis's
/// source changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stretch {
    pub first: u8,
    pub end: u8,
    pub x: Source,
    pub y: Source,
}

impl Stretch {
    /// Whether a line of the stretch needs the HBlank interrupt.
    pub fn by_line(&self) -> bool {
        self.x == Source::Lines || self.y == Source::Lines
    }
}

/// The program's raster bands, present when some scene names one.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Raster {
    /// Each scene's stretches in line order, covering the screen; empty
    /// for a scene that names no band.
    pub scenes: Vec<Vec<Stretch>>,
    /// Each scene's fill routine ([`super::Program::routines`]), which
    /// phase 6 calls; None for a scene that names no band.
    pub fills: Vec<Option<usize>>,
    /// Whether some band moves each axis, [x, y]: an axis that is moved
    /// keeps two 256-byte pages, one shown and one filled.
    pub axes: [bool; 2],
}
