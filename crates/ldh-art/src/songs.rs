//! Songs, read and packed by gbcli's own song reader and blob writer, the
//! two calls its `song` op makes (`gbcli-build`'s `music.rs`): a `.uge`
//! (v0 to v6) or song text in, the RGBDS source and the packed blob out, so
//! a browser makes the blob `ldh-music` plays with no gbcli process. The
//! dependency is `gbcli-music` without its piano roll, which would pull the
//! emulator's C into a wasm build.

use gbcli_music::{SongError, read_song, rgbds_blob, rgbds_text};
use ldh_ir::lir::{Song, SongArt};

use crate::error::ArtError;
use crate::request::SongIn;

/// Each of `songs` converted, in order. A song that asks to be ticked by
/// the timer is refused, since edition 1 ticks the driver once a frame.
pub fn convert_songs(songs: &[SongIn]) -> Result<Vec<SongArt>, ArtError> {
    songs.iter().map(convert).collect()
}

fn convert(song: &SongIn) -> Result<SongArt, ArtError> {
    let file = &song.file;
    let unreadable = |why: String, remedy: &str| ArtError::Song {
        song: song.name.clone(),
        file: file.clone(),
        why,
        remedy: remedy.to_owned(),
    };
    let loaded = read_song(&song.bytes).map_err(|e| {
        // The words gbcli's `song_unreadable` gives: the path, then the
        // problem located (song text's line and column follow a colon, a
        // `.uge`'s byte a colon and a space).
        let separator = match e {
            SongError::Text(_) => ":",
            SongError::Uge(_) => ": ",
        };
        unreadable(format!("{file}{separator}{e}"), e.remedy())
    })?;
    if loaded.song.timer_enabled != 0 {
        return Err(ArtError::SongTimer {
            song: song.name.clone(),
            file: file.clone(),
        });
    }
    let asm = rgbds_text(&loaded.song, &Song::descriptor_of(&song.name))
        .map_err(|r| unreadable(format!("{file}: {}", r.message()), r.remedy()))?;
    Ok(SongArt {
        name: song.name.clone(),
        asm,
        blob: rgbds_blob(&loaded.song),
    })
}
