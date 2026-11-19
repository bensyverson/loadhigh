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
    /// The camera streamer, when a scene shows a map past the hardware map.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stream: Option<Stream>,
}

/// The camera streamer (05 ▸ Camera and streaming, Revision 567; leaf
/// PScoJV): a scene's `cell 8` map longer than the hardware map on an
/// axis, ROM or `edits`, held there as a ring of [`Stream::ring`] lines,
/// which follows the camera last in phase 6 and queues the lines it gains
/// in the room the tick leaves. Its geometry is ldh-target's stream.rs,
/// from which the lowering takes every figure here.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stream {
    /// The ring's length on each axis, the hardware map's (32).
    pub ring: u8,
    /// How many lines the ring keeps behind the camera's first.
    pub behind: u8,
    /// A tile's side in pixels.
    pub tile_px: u8,
    /// The address of the first hardware map's top-left cell, where a
    /// streamed map's picture starts.
    pub origin: u16,
    /// The due list's capacity, in lines: the ring's length on each axis
    /// some streamed map is ringed along. The state is the [`super::Memory`]
    /// symbol `wStream`, [`Stream::bytes`] long: the shown map's handle
    /// ($FF for none), the scene's `allow tear`, the ring's first column
    /// and row, the last first column and row ($FF on an axis the
    /// hardware map holds the map whole along), the map's columns and
    /// rows, the room, whether the tick is unbudgeted, the due list's
    /// head (a byte offset) and count, nine scratch bytes, then `due`
    /// entries of { axis, line, next cell }, then a hardware row's bytes,
    /// where a row's run is gathered (ldh-gb stream.asm).
    pub due: u8,
    /// By map handle ([`super::Program::maps`]): the ring's last first
    /// column and row, None on an axis the map is not ringed along; None
    /// for a map no scene streams.
    pub maps: Vec<Option<[Option<u8>; 2]>>,
    /// By scene: whether its writes opt their group in to tearing (`allow
    /// tear`), as the streamer's are on the interpreter.
    pub tear: Vec<bool>,
}

impl Stream {
    /// The state's header bytes, before the due list.
    pub const HEADER: u16 = 21;

    /// The state's bytes for a due list of `due` lines and rings of
    /// `ring` lines: the header, the list, a row's run.
    pub fn bytes(due: u8, ring: u8) -> u16 {
        Self::HEADER + 3 * u16::from(due) + u16::from(ring)
    }
}
