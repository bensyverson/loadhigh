//! A `seamless` scene change while it runs (04 §7 ▸ Tile data under
//! `seamless`, and the seamless fade): `goto X seamless fade N`'s N
//! fade-out ticks, in which the old scene's other trails run on; the new
//! scene's ticks while it is `loading`, in which, from the second, the
//! stream set's tiles take the room each tick's other writes leave, last in
//! phase 6, and a set that gets none takes a frame of its own (starve.rs);
//! and N fade-in ticks. Until it is whole another `goto` changes nothing.
//!
//! The stream set is the compiler's (06 ▸ Streaming in the trace): one
//! function, ldh-ir's tile slots, which the ROM's loads read too, gives a
//! tile count for each pair of scenes; a host may give its own for a pair
//! ([`Placement::stream_sets`], which wins; open question 475).
//! The fade's shifts are traced; the interpreter has no palettes to shift.

use std::collections::{BTreeMap, BTreeSet};

use ldh_ir::{Fade, FadePhase};
use ldh_target::Write;

use crate::memory::World;
use crate::model::Model;
use crate::queue::Append;

/// What the compiler's placement decides that a run reads, given by its
/// host (open question 475); what it leaves out of a part's tiles streams
/// nothing, and of the stream sets is the shared tile slots'.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Placement {
    /// Each seamless change's stream set, as the tiles it streams, keyed
    /// by the old scene's name and the new one's. A pair left out takes
    /// the shared tile slots' count (ldh-ir tile_slots.rs), the one the
    /// ROM streams, so a host that gives none has the compiler's; a pair
    /// given here wins.
    pub stream_sets: BTreeMap<(String, String), u32>,
    /// The tiles each part of a sprite draws in, keyed by the sprite's
    /// name and the part's (04 §7 ▸ Sprite parts ▸ What the build stores).
    pub part_tiles: BTreeMap<(String, String), u32>,
    /// The scenes whose tile set holds a sprite, as (scene, sprite).
    pub holds: BTreeSet<(String, String)>,
    /// Each parted sprite's composed art, by the sprite's name (ldh-assets'
    /// `parts`): its slots, which a part's streamed tiles land in, in slot
    /// order, and what each shows under a look (oam.rs; question 783 (a)).
    pub parts: BTreeMap<String, ldh_ir::lir::PartsArt>,
    /// Each sprite sheet's converted art, by the sprite's name, which a
    /// `sprites cycle` scene's order counts objects from each tick
    /// (cycle.rs): the art a host draws with (`--shot`); without it a
    /// cycled scene's order does not move.
    pub sheets: BTreeMap<String, crate::art::ConvertedImage>,
    /// Each variable font's converted glyphs, by the font's name (ldh-assets'
    /// `fonts`): its glyphs' widths and rows, which a text in it is laid
    /// out and drawn by (vartype.rs; 04 §7 ▸ Fonts in text). Without them
    /// a text in a variable font stops by name.
    pub fonts: BTreeMap<String, ldh_ir::lir::FontArt>,
    /// The glyphs the program's texts show, which a restore maps a saved
    /// text's codes back through (05 ▸ Save/SRAM; ldh-ir's
    /// [`ldh_ir::sav::save_glyphs`] gives them): `ldh test` hands them for
    /// every test's interpreter, so a restored glyph — a named one, or a
    /// scalar past the BMP — is the glyph itself. None, which a run without
    /// a host's list keeps, maps a code through its code point alone.
    pub save_glyphs: Option<Vec<ldh_ir::ast::Glyph>>,
}

/// A seamless change in progress.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Change {
    /// `fade N`'s N, if the change fades.
    pub fade: Option<u16>,
    pub stage: Stage,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// The `goto`'s tick and the fade-out: `done` of N ticks have run.
    /// Once `done` is N the new scene has started, in phase 5 of the last.
    Out { to: usize, done: u16, issued: u32 },
    /// The new scene, until its map draw and stream set have landed.
    Loading { landed: bool },
    /// The fade-in: `done` of N ticks have run.
    In { done: u16 },
}

impl Change {
    /// A `goto X seamless fade n` issued in tick `issued`.
    pub fn faded(to: usize, n: u16, issued: u32) -> Self {
        Change {
            fade: Some(n),
            stage: Stage::Out {
                to,
                done: 0,
                issued,
            },
        }
    }

    fn n(&self) -> u16 {
        self.fade.unwrap_or(0)
    }

    /// Whether a `goto` now stops its trail and changes nothing: until
    /// `loading` is false and any fade-in has ended.
    pub fn blocks(&self) -> bool {
        !matches!(self.stage, Stage::In { done } if done == self.n())
    }

    /// `loading` as a script reads it: from the new scene's start until
    /// its tiles have landed.
    pub fn loading(&self) -> bool {
        match self.stage {
            Stage::Out { done, .. } => done == self.n(),
            Stage::Loading { landed } => !landed,
            Stage::In { .. } => false,
        }
    }

    /// The fade as the record traces it (04: after tick i of the fade-out
    /// s = ⌊3i ÷ N⌋, 3 while `loading`, after tick j of the fade-in
    /// s = 3 − ⌊3j ÷ N⌋). The fade-out is the N ticks after the `goto`'s,
    /// so the `goto`'s own tick, none of them done, traces no fade.
    pub fn traced(&self) -> Option<Fade> {
        let n = u32::from(self.fade?);
        let third = |k: u16| (3 * u32::from(k) / n) as u8;
        Some(match self.stage {
            Stage::Out { done: 0, .. } => return None,
            Stage::Out { done, .. } => Fade {
                shifts: third(done),
                phase: FadePhase::Out,
            },
            Stage::Loading { .. } => Fade {
                shifts: 3,
                phase: FadePhase::Blank,
            },
            Stage::In { done } => Fade {
                shifts: 3 - third(done),
                phase: FadePhase::In,
            },
        })
    }
}

/// Phase 5, before a `goto` applies: a fade-out tick is counted, and the
/// last one starts the new scene.
pub fn phase5(world: &mut World<'_>) {
    let Some(c) = &mut world.change else { return };
    let n = c.fade.unwrap_or(0);
    if let Stage::Out { to, done, issued } = &mut c.stage
        && *issued != world.ticks
        && *done < n
    {
        *done += 1;
        if *done == n {
            world.goto = Some((*to, true));
        }
    }
}

/// Phase 5, after a seamless `goto` started scene `to` from `from`: the
/// stream set is the pair's, and what was left of an earlier one is
/// discarded (04: "any scene change discards what is left in the
/// stream"). An unfaded change is `loading` at once; a faded one moves
/// on at the next phase 6, so this tick still traces its fade-out.
pub fn started(model: &Model<'_>, world: &mut World<'_>, from: usize, to: usize) {
    let key = (
        model.scenes[from].name.to_owned(),
        model.scenes[to].name.to_owned(),
    );
    // The host's table wins for a pair it names; else the shared slots'
    // (ldh-ir tile_slots.rs), which the ROM streams, so a run with no ROM
    // and no art (`ldh run`) holds `loading` as long as the cartridge does.
    world.stream_left = world
        .placement
        .stream_sets
        .get(&key)
        .copied()
        .unwrap_or_else(|| shared_stream(model, from, to));
    world.starved.tiles = 0;
    crate::parts::set_started(model, world, from, to);
    if world.change.is_none_or(|c| !c.blocks()) {
        world.change = Some(Change {
            fade: None,
            stage: Stage::Loading { landed: false },
        });
    }
}

/// The tiles of the change from scene `from` to scene `to` that the
/// shared tile slots stream: the new scene's tilesets the old one does not
/// hold, none while every tileset is resident.
fn shared_stream(model: &Model<'_>, from: usize, to: usize) -> u32 {
    ldh_ir::tile_slots::place(model.typed, usize::from(ldh_ir::lir::FIRST_GLYPH))
        .map_or(0, |slots| slots.stream_tiles(from, to) as u32)
}

/// A scene start through a cut: no change is in progress after it.
pub fn cut(world: &mut World<'_>) {
    world.change = None;
    world.stream_left = 0;
}

/// Phase 6, before the drain: the change moves on a stage, and while it is
/// `loading` the stream's share of this tick is queued, last.
pub fn before_drain(model: &Model<'_>, world: &mut World<'_>) {
    // The tick that changes scene is the old scene's last, the fade-out's
    // too: the stage moves on, and the stream starts, in the new scene's
    // first, behind its map draw.
    let changing = world.seamless_draw.is_some();
    if let Some(c) = world.change.filter(|_| !changing) {
        let n = c.n();
        let stage = match c.stage {
            Stage::Out { done, .. } if done == n => Some(Stage::Loading { landed: false }),
            Stage::Loading { landed: true } => Some(Stage::In { done: 1 }),
            Stage::In { done } if done == n => None,
            Stage::In { done } => Some(Stage::In { done: done + 1 }),
            s => Some(s),
        };
        world.change = stage.map(|stage| Change { stage, ..c });
    }
    // The new scene's first tick opens with the map draw and streams none of
    // the set, as the cartridge's `TilesStep`.
    let first = changing || world.queue.draw_open();
    let set = if !first && world.change.is_some_and(|c| c.loading()) {
        world.stream_left
    } else {
        0
    };
    if set == 0 && world.part_waiting.is_empty() {
        world.starved.parts = 0;
        return;
    }
    let p = model.profile();
    let b = &p.write_budget;
    let charged = world.queue.charged() + b.group_header;
    // The stream set's tiles, then the parts' (slot order is the
    // placement's). The set's share is capped so a tick that also starts
    // notes fits its frame; the parts then take the room the drain leaves
    // after the set's entries, as the cartridge's PartsStep computes it.
    let from_set = if set > 0 {
        take(model, world, charged)
    } else {
        0
    };
    // A tick whose room the map draw still fills is not starved: `loading`
    // goes on landing.
    if set > 0 && (from_set > 0 || !world.queue.drawing()) {
        crate::starve::count(&mut world.starved.tiles, from_set, true);
    }
    let after = charged + from_set * (u32::from(p.vram.tile_bytes) + b.entry);
    // A tick that strikes or stops a note queues no unit: its own work
    // leaves no room for the scan, and both executors read the image's
    // marks here, before the tick's publish clears them.
    let units = if crate::sound::strikes_or_stops(model, world) {
        0
    } else {
        b.parts_share(after)
    };
    // Nothing fits: the tick queues nothing and reads no descriptor, as the
    // cartridge's `PartsStep` returns before its scan.
    let part_tiles = if units == 0 {
        0
    } else {
        crate::parts::take(model, world, 2 * units)
    };
    let waiting = !world.part_waiting.is_empty();
    crate::starve::count(&mut world.starved.parts, part_tiles, waiting);
    let how = Append {
        flushed: world.flushed(),
        ..Append::default()
    };
    queue_tiles(model, world, from_set, how);
    crate::parts::queue_units(model, world, part_tiles / 2, how);
}

/// Takes from the stream set what a tick charged `charged` has room for
/// (04 §7 ▸ Tile data under `seamless`), and gives how many.
pub(crate) fn take(model: &Model<'_>, world: &mut World<'_>, charged: u32) -> u32 {
    let p = model.profile();
    let n = p
        .write_budget
        .tiles_share(p.vram.tile_bytes, charged)
        .min(world.stream_left);
    world.stream_left -= n;
    n
}

/// Queues `n` of the set's tiles, a tile's entry each.
pub(crate) fn queue_tiles(model: &Model<'_>, world: &mut World<'_>, n: u32, how: Append) {
    let p = model.profile();
    for k in 0..n {
        // Which slots the set holds is the placement's; every slot's data
        // is a whole tile within a page, so any one is shaped alike.
        let slot = (k as u16) % p.vram.tiles;
        if let Some(address) = p.vram.tile_address(slot) {
            let w = Write {
                address,
                length: p.vram.tile_bytes,
            };
            world
                .queue
                .write(&p.write_budget, w, how, None, &mut world.screen);
        }
    }
}

/// Phase 6, after the drain: `loading` ends in the drain that lands the
/// map draw and the stream set's last tile; an unfaded change is then
/// over.
pub fn after_drain(world: &mut World<'_>) {
    let Some(c) = &mut world.change else { return };
    if c.stage == (Stage::Loading { landed: false })
        && world.seamless_draw.is_none()
        && world.stream_left == 0
        && !world.queue.drawing()
    {
        if c.fade.is_some() {
            c.stage = Stage::Loading { landed: true };
        } else {
            world.change = None;
        }
    }
}
