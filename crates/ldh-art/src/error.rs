//! What stopped a conversion: always a file, and why.

use std::fmt;

/// An image the converter refused, naming its file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ArtError {
    /// A feature the converter does not handle (an interlaced PNG, a `dmg`
    /// override sheet, a font): never converted some other way.
    Unsupported { file: String, feature: String },
    /// Bytes that are not a PNG the decoder reads.
    Undecodable { file: String, why: String },
    /// A font file gbcli's reader does not read: its line and message.
    Font { file: String, why: String },
    /// A shape the Game Boy cannot hold (gbcli's image limits): a size that
    /// is no whole tiles, a frame that does not tile its sheet, too many
    /// tiles, too many colors.
    Limit { file: String, why: String },
    /// A sheet's frames cannot be padded to 8x16 objects: the sheet is not
    /// whole frames of the declared size.
    Unpadded { file: String, why: String },
    /// A sprite sheet paints an opaque pixel whose shade is white, which no
    /// color index shows under OBP `$E4`, index 0 being clear.
    OpaqueWhite { sheet: String, file: String },
    /// A song file gbcli's reader does not read: the problem as gbcli's
    /// `song` op words it, with its remedy.
    Song {
        song: String,
        file: String,
        why: String,
        remedy: String,
    },
    /// A song that asks to be ticked by the timer (`timer on`); edition 1
    /// ticks the driver once a frame.
    SongTimer { song: String, file: String },
}

impl ArtError {
    /// The file the error is about.
    pub fn file(&self) -> &str {
        match self {
            ArtError::Unsupported { file, .. }
            | ArtError::Undecodable { file, .. }
            | ArtError::Font { file, .. }
            | ArtError::Limit { file, .. }
            | ArtError::Unpadded { file, .. }
            | ArtError::OpaqueWhite { file, .. }
            | ArtError::Song { file, .. }
            | ArtError::SongTimer { file, .. } => file,
        }
    }
}

impl fmt::Display for ArtError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ArtError::Unsupported { file, feature } => {
                write!(f, "{file}: the converter does not handle {feature}")
            }
            ArtError::Undecodable { file, why } => {
                write!(f, "{file} is not a PNG the converter reads: {why}")
            }
            ArtError::Font { file, why } => write!(f, "{file} is not a font gbcli reads: {why}"),
            ArtError::Limit { file, why } => write!(f, "{file}: {why}"),
            ArtError::Unpadded { file, why } => {
                write!(f, "{file}: cannot pad its frames to 8x16 objects: {why}")
            }
            ArtError::OpaqueWhite { sheet, file } => write!(
                f,
                "{file}: the sheet `{sheet}` paints a color the shade rule makes white \
                 (shade 0), which no sprite can show, its color 0 being clear"
            ),
            ArtError::Song {
                song,
                file,
                why,
                remedy,
            } => write!(
                f,
                "song {song}: {file} is neither a hUGETracker .uge nor song text: {why} ({remedy})"
            ),
            ArtError::SongTimer { song, file } => write!(
                f,
                "song {song}: {file} asks to be played by the timer (timer on), and the \
                 player ticks a song once a frame"
            ),
        }
    }
}

impl std::error::Error for ArtError {}
