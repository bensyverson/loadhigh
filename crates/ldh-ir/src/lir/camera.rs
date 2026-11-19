//! `camera` on the ROM (leaf hvUY9C).

use serde::{Deserialize, Serialize};

/// `camera` on the ROM (04 §7 ▸ Camera; 06 ▸ Interrupts step 2): a `v2`
/// of `px` at the [`super::Memory`] symbol `wCamera` (x, then y, each 3 bytes,
/// low byte first), (0, 0) at every scene start, held after each write
/// ([`super::Op::CameraClamp`]) between 0 and the bound the scene's start
/// stores in `wCamMax` (x, then y, each a `u16` of whole pixels),
/// published with the frame as SCX and SCY, and taken off each sprite's
/// position in phase 6.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Camera {
    /// Each map's bound by handle ([`super::Program::maps`]): its size in pixels
    /// less the screen's, or 0 where the screen is the larger.
    pub map_max: Vec<[u16; 2]>,
    /// The bound in a scene with no map: the hardware background map's
    /// size less the screen's.
    pub bare_max: [u16; 2],
}
