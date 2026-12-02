//! The music's state (04 §7a ▸ Music, Revision 1369; project/2026-11-21-
//! song-path.md ▸ Decisions 4): the interpreter models the current song
//! and whether it plays, not the driver, which would be a second
//! hUGEDriver in Rust. The state is the run's, not a scene's, so a scene
//! start keeps it; the trace carries it only in a program that declares a
//! `song` (ldh-ir `MusicRecord`).

use ldh_ir::ast::{AssetId, AssetKind, Music, SceneSetting};
use ldh_ir::{MusicRecord, MusicState};

use crate::memory::World;
use crate::model::Model;

/// A `music` statement that ran.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MusicEvent {
    Play(usize),
    Pause,
    Rewind,
    Stop,
}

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
pub(crate) fn statement(
    model: &Model<'_>,
    world: &mut World<'_>,
    m: &Music,
    song: Option<AssetId>,
) {
    world.music_events.push(match (m, song) {
        (Music::Play(_), Some(id)) => MusicEvent::Play(handle(model, id)),
        (Music::Play(_), None) => return,
        (Music::Pause, _) => MusicEvent::Pause,
        (Music::Rewind, _) => MusicEvent::Rewind,
        (Music::Stop, _) => MusicEvent::Stop,
    });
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

/// A song's handle as the ROM numbers it: its place among the program's
/// songs in source order (file, then position; the asset table is by name),
/// from 1 (ldh-lower songs.rs ▸ `number`).
fn handle(model: &Model<'_>, id: AssetId) -> usize {
    let key = |a: &ldh_ir::ast::AssetDecl| (a.origin.file, a.origin.span.start);
    let mine = key(&model.typed.assets[id.index()]);
    let before = model
        .typed
        .assets
        .iter()
        .filter(|a| a.kind == AssetKind::Song && key(a) < mine);
    before.count() + 1
}

/// The voices the song may not touch as the tick ends: the scene's, and
/// pulse two while an inline tone sounds (ldh-gb music.rs ▸ `MusicPublish`).
pub(crate) fn voice_mask(model: &Model<'_>, world: &World<'_>) -> u8 {
    const PULSE2: u8 = 1 << 1;
    let owned = model.typed.scenes.get(world.scene_index).map_or(0, |s| {
        s.settings.iter().fold(0, |m, setting| match setting {
            SceneSetting::Voices(None) => 0xF,
            SceneSetting::Voices(Some(vs)) => vs.iter().fold(m, |m, v| m | 1 << *v as u8),
            _ => m,
        })
    });
    if world.effect.is_some() {
        owned | PULSE2
    } else {
        owned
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
