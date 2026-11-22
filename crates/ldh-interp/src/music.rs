//! The music's state (04 §7a ▸ Music, Revision 1369; project/2026-11-21-
//! song-path.md ▸ Decisions 4): the interpreter models the current song
//! and whether it plays, not the driver, which would be a second
//! hUGEDriver in Rust. The state is the run's, not a scene's, so a scene
//! start keeps it; the trace carries it only in a program that declares a
//! `song` (ldh-ir `MusicRecord`).

use ldh_ir::ast::{AssetId, AssetKind, Music};
use ldh_ir::{MusicRecord, MusicState};

use crate::memory::World;
use crate::model::Model;

/// The current song and its state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Current {
    pub song: Option<AssetId>,
    pub state: MusicState,
}

/// `music NAME` (`Some(id)`), `pause`, `rewind` or `stop`: NAME continues
/// when it is already the current song, playing or paused, and any other
/// song replaces it from its beginning; `pause` keeps a current song's
/// place; `rewind` restarts the current song in its state, which the state
/// does not show; `stop` ends the song. With no current song, `pause` and
/// `rewind` do nothing.
pub(crate) fn statement(world: &mut World<'_>, m: &Music, song: Option<AssetId>) {
    let c = &mut world.music;
    match (m, song) {
        (Music::Play(_), Some(id)) => {
            c.song = Some(id);
            c.state = MusicState::Playing;
        }
        (Music::Pause, _) if c.song.is_some() => c.state = MusicState::Paused,
        (Music::Stop, _) => *c = Current::default(),
        _ => {}
    }
}

/// The record's `music`: none in a program that declares no `song`.
pub(crate) fn traced(model: &Model<'_>, c: Current) -> Option<MusicRecord> {
    let typed = model.typed;
    if !typed.assets.iter().any(|a| a.kind == AssetKind::Song) {
        return None;
    }
    Some(MusicRecord {
        song: c.song.map(|id| typed.assets[id.index()].name.clone()),
        state: c.state,
    })
}
