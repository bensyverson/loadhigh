//! The `dmg` target's songs (project/2026-11-21-song-path.md ▸ Decisions
//! 1): each `song` declaration's file resolved, by its `from` or by
//! convention (`assets/song/NAME.uge`, or song text as
//! `assets/song/NAME.song`), and converted by gbcli's `song` op to the
//! RGBDS source hUGEDriver plays it from, its labels scoped to
//! [`Song::descriptor_of`]. A song is a program, not data (its routines
//! are code), so it travels as source the build assembles beside the
//! program's own (ldh-gb hugedriver.rs).
//!
//! Refused by name, each before the build assembles anything: a song with
//! no file, one with both conventional files, a file of neither form
//! (gbcli's problem kept), and a song that asks to be ticked by the timer
//! (`timer on`): edition 1 ticks the driver once a frame, in the VBlank
//! handler (06 ▸ VBlank handler step 6).

use std::path::Path;

use gbcli_protocol::{ErrorCode, SongArgs};
use ldh_gbcli::{HarnessError, Serve};
use ldh_ir::ast::{AssetDecl, AssetKind, Program};
use ldh_ir::lir::{Song, SongArt};

use crate::convert::AssetError;

/// The file extensions a song's file has by convention, in the order a
/// declaration without `from` looks for them: hUGETracker's, then gbcli's
/// song text.
pub const SONG_EXTENSIONS: [&str; 2] = ["uge", "song"];

/// Each `song` of `program`, a game in folder `root`, converted by the gbcli
/// at `binary` (its session store under `work`), in declaration order. A
/// program with no `song` starts no gbcli.
pub fn songs(
    binary: &Path,
    program: &Program,
    root: &Path,
    work: &Path,
) -> Result<Vec<SongArt>, AssetError> {
    let mut decls: Vec<&AssetDecl> = program
        .assets
        .iter()
        .filter(|a| a.kind == AssetKind::Song)
        .collect();
    if decls.is_empty() {
        return Ok(Vec::new());
    }
    decls.sort_by_key(|a| (a.origin.file, a.origin.span.start));
    // Every file is found before gbcli starts, so a missing one is named
    // without it.
    let files: Vec<String> = decls
        .iter()
        .map(|a| song_file(a, root))
        .collect::<Result<_, _>>()?;
    let store = work.join(".gbcli");
    std::fs::create_dir_all(&store).map_err(|e| AssetError::Unreadable {
        path: store.clone(),
        why: e.to_string(),
    })?;
    let mut serve = Serve::start(binary, work, None).map_err(AssetError::Gbcli)?;
    let mut out = Vec::new();
    for (a, file) in decls.iter().zip(files) {
        let made = serve
            .song(SongArgs {
                path: root.join(&file).display().to_string(),
                descriptor: Song::descriptor_of(&a.name),
                packed: true,
            })
            .map_err(|e| match e {
                HarnessError::Gbcli { error, .. } if error.code == ErrorCode::SongUnreadable => {
                    AssetError::SongUnreadable {
                        song: a.name.clone(),
                        path: file.clone(),
                        why: error.message,
                        remedy: error.remedy,
                    }
                }
                e => AssetError::Gbcli(e),
            })?;
        if made.timer.is_some() {
            return Err(AssetError::SongTimer {
                song: a.name.clone(),
                path: file,
            });
        }
        out.push(SongArt {
            name: a.name.clone(),
            asm: made.asm,
            // Asked for as `packed`: a gbcli that answers none is a defect
            // of the pin, caught here rather than as a silent song.
            blob: made.blob.ok_or_else(|| {
                AssetError::Gbcli(HarnessError::Pipe(format!(
                    "gbcli's `song` answered no packed blob for {}",
                    a.name
                )))
            })?,
        });
    }
    Ok(out)
}

/// Song `a`'s file, relative to `root` as the program names it: its
/// `from`, else the one conventional file that exists.
fn song_file(a: &AssetDecl, root: &Path) -> Result<String, AssetError> {
    let missing = |path: String| AssetError::SongMissing {
        song: a.name.clone(),
        path,
    };
    if let Some(path) = &a.path {
        return if root.join(path).is_file() {
            Ok(path.clone())
        } else {
            Err(missing(path.clone()))
        };
    }
    let [first, second] = SONG_EXTENSIONS.map(|ext| format!("assets/song/{}.{ext}", a.name));
    match (root.join(&first).is_file(), root.join(&second).is_file()) {
        (true, true) => Err(AssetError::SongAmbiguous {
            song: a.name.clone(),
            paths: [first, second],
        }),
        (true, false) => Ok(first),
        (false, true) => Ok(second),
        (false, false) => Err(missing(first)),
    }
}
