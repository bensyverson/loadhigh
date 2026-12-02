//! The song's bytes: gbcli's packed blob, checked once and then read the way
//! the ROM's driver reads its song (`hUGE_init` ▸ the descriptor).

use core::fmt;

/// Bytes of the descriptor: the tempo, then ten pointers (the order count,
/// the four orders, the three instrument tables, the routines, the waves).
const DESCRIPTOR_BYTES: usize = 21;

/// The routines table's size: 16 routines, one `ret` each when empty.
const ROUTINES: usize = 16;

/// A song, as the blob gbcli's `song` op answers with `packed` set (its
/// `SongAsm::blob`): the descriptor at offset 0 and every pointer an offset
/// from there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Song {
    bytes: Vec<u8>,
}

/// Why a blob is no song this crate can play.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SongError {
    /// Fewer bytes than the descriptor.
    TooShort { len: usize },
    /// A descriptor pointer past the end (one at the end is an empty table).
    Pointer {
        field: &'static str,
        to: u16,
        len: usize,
    },
    /// A `6xy` routine that holds code. The ROM runs it as Z80; a port cannot.
    Routine { index: usize },
}

impl fmt::Display for SongError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SongError::TooShort { len } => write!(
                f,
                "a song blob is at least {DESCRIPTOR_BYTES} bytes, this one is {len}"
            ),
            SongError::Pointer { field, to, len } => write!(
                f,
                "the song's {field} pointer is {to}, past its {len} bytes"
            ),
            SongError::Routine { index } => write!(
                f,
                "the song's 6xy routine {index} holds code, which the Rust driver cannot run \
                 (it is Z80 on the ROM); clear the routine or play the ROM"
            ),
        }
    }
}

impl std::error::Error for SongError {}

/// The descriptor's pointers, in the order the driver copies them.
const FIELDS: [&str; 10] = [
    "order count",
    "order 1",
    "order 2",
    "order 3",
    "order 4",
    "duty instruments",
    "wave instruments",
    "noise instruments",
    "routines",
    "waves",
];

impl Song {
    /// The song `bytes` hold, refusing one with a non-empty routine.
    pub fn from_blob(bytes: &[u8]) -> Result<Song, SongError> {
        if bytes.len() < DESCRIPTOR_BYTES {
            return Err(SongError::TooShort { len: bytes.len() });
        }
        let song = Song {
            bytes: bytes.to_vec(),
        };
        for (i, field) in FIELDS.iter().enumerate() {
            let to = song.word(1 + 2 * i as u16);
            if usize::from(to) > song.bytes.len() {
                return Err(SongError::Pointer {
                    field,
                    to,
                    len: song.bytes.len(),
                });
            }
        }
        let table = song.word(DESCRIPTOR_BYTES as u16 - 4);
        let start = |i: usize| song.word(table.wrapping_add(2 * i as u16));
        for index in 0..ROUTINES {
            let end = if index + 1 < ROUTINES {
                start(index + 1)
            } else {
                table
            };
            // An empty routine is its one `ret`.
            if end.wrapping_sub(start(index)) != 1 {
                return Err(SongError::Routine { index });
            }
        }
        Ok(song)
    }

    /// Ticks per row at the song's start (0 is 256).
    pub fn ticks_per_row(&self) -> u8 {
        self.byte(0)
    }

    /// Entries in each channel's order list, times two (`order_cnt`).
    pub fn order_count(&self) -> u8 {
        self.byte(self.word(1))
    }

    /// The blob's size.
    pub fn len(&self) -> usize {
        self.bytes.len()
    }

    /// Whether the blob is empty (it never is: a song has a descriptor).
    pub fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }

    /// The byte at `at`; a read past the blob is 0 (the ROM reads whatever
    /// follows the song there).
    pub(crate) fn byte(&self, at: u16) -> u8 {
        self.bytes.get(usize::from(at)).copied().unwrap_or(0)
    }

    /// The little-endian word at `at`.
    pub(crate) fn word(&self, at: u16) -> u16 {
        u16::from(self.byte(at)) | (u16::from(self.byte(at.wrapping_add(1))) << 8)
    }
}
