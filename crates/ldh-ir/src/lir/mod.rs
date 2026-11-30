//! LIR, the compiler's intermediate representation (design part 06 ▸ LIR):
//! a typed, flat, resumable program over static memory, which `ldh-lower`
//! makes from the typed AST and `ldh-gb` turns into assembly. It is
//! internal to the compiler; `ldh ir --json` prints it for inspection, and
//! it is not an interchange format.
//!
//! Everything here is target-neutral: offsets, addresses, trail shapes,
//! walk order, dispatch lists and raise rules follow from the typed AST and
//! the target's profile, and the code that realizes them (patterns.md) is
//! the backend's.

mod animtiles;
mod camera;
mod canvases;
mod cartridge;
mod code;
mod fonts;
mod hole_shape;
mod kernel_words;
mod maps;
mod palettes;
mod pictures;
mod raster;
mod saves;
mod scalar;
mod songs;
mod sound;
mod sprite_cycle;
mod sprite_parts;
mod sprites;
mod stamps;
mod term;
mod text_store;
mod text_waits;
mod tilesets;
mod visit;
mod vram;

use serde::{Deserialize, Serialize};

use crate::input::Button;

pub use animtiles::{
    AnimBase, AnimDecl, AnimSet, AnimSource, AnimTiles, MAX_DECLS as MAX_ANIM_DECLS,
};
pub use camera::{Camera, Stream, StreamMap};
pub use canvases::{Canvas, CanvasDraw, CanvasRead};
pub use cartridge::{Cartridge, RomLayout, Title};
pub use code::{
    Arith, ArrayAt, BlitPicture, Block, BlockId, Compare, Cond, EmitVia, Fading, FixedShow, Op,
    Operand, Ring, TextCol, TextPiece, TextRun,
};
pub use fonts::{FontArt, FontArtGlyph, FontRun, OwnedTiles, VarGlyphs};
pub use hole_shape::{DIR_NAMES, HoleRefusal, HoleShape, hole_shape, named_members};
pub use kernel_words::{Kernel, is_wide};
pub use maps::{EditLog, LegendSpawn, Map, Point, Points, SceneMap, ShownMap};
pub use palettes::{Palette, PaletteArt};
pub use pictures::{Picture, PictureArt};
pub use raster::{Axis, Raster, SHOW_ALL_SHOWN_AT, Source, Stretch};
pub use saves::{SAV_TEXT, SAV_TEXT_BYTES, SAVE_WORDS, SAVE_WORDS_BYTES, SavedVar, Saves, VarSeg};
pub use songs::{AsmSource, MusicOp, Song, SongArt};
pub use sound::Sound;
pub use sprite_cycle::{SpriteCycle, cycle_step};
pub use sprite_parts::{Look, LookPart, PartSlot, PartsArt, SlotObject, SpriteParts, UNIT_BYTES};
pub use sprites::{Anim, ArtObject, Object, Sheet, SheetArt, Sprites};
pub use stamps::{StampObject, StampSheet, bake_frame};
pub use term::{EndAction, Seamless, Term};
pub use text_store::{DescPiece, ElemAt, ElemBase, ElemIndex, GLYPH_COPY, HOLE_GLYPHS, TextDesc};
pub use text_waits::{
    BOX_COLS, BOX_MORE_COL, BOX_ROW_GLYPHS, BOX_ROW_PX, BOX_TEXT_COL, CURSOR_GLYPH, DYN_HEAD,
    DynSay, FIXED_GLYPH_PX, MORE_GLYPH, MenuWait, SayWait, StoredSay, TARGET_LIT, TEXT_WAIT_STATE,
    Targets, TextWait, TextWaitRun, VAR_STEP_LETTERS, VAR_TYPE_BYTES, VarSayWait, var_type_address,
};
pub use tilesets::{SlotSet, StripSize, TileRun, TileScopes, TilesetArt};
pub use vram::{
    BACKGROUND_TILES, OBJECT_TILES, TILE_BYTES, TILE_DATA, TILE_DATA_BYTES, background_address,
    background_runs, object_address,
};

/// The tile a background map cell never written shows: kept blank (all
/// shade 0) as the interpreter draws such a cell, so nothing else is
/// placed there (06 ▸ Memory layout ▸ VRAM; review rv121 F1).
pub const BLANK_TILE: u8 = 0;

/// The game font's first glyph number, its tile: the one past
/// [`BLANK_TILE`].
pub const FIRST_GLYPH: u8 = BLANK_TILE + 1;

/// The bytes of expression temporaries, [`Operand::Tmp`] 0 to 7
/// (patterns.md §1): what the lowering allocates from and the backend
/// keeps in HRAM.
pub const TEMP_BYTES: u8 = 8;

/// A whole lowered program.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Program {
    pub edition: u32,
    /// The target's name, as `game { target: … }` spells it.
    pub target: String,
    pub memory: Memory,
    /// The `var`s in declaration order, each `offset` an absolute address.
    pub vars: Vec<Field>,
    /// Event names; an event's index here is its [`EventId`].
    pub events: Vec<String>,
    /// Actor kinds in declaration order (the walk's order).
    pub kinds: Vec<Kind>,
    /// Scenes in declaration order.
    pub scenes: Vec<Scene>,
    /// Every pool and single actor's slots, kinds in declaration order;
    /// a group sits at one address in every scene that holds it.
    pub groups: Vec<SlotGroup>,
    pub scripts: Vec<Script>,
    /// Every `proc` and `fn` called by K1, each its own code: entered by
    /// `call`, left by [`Term::Return`], its arguments, locals and value
    /// in its static frame (06 ▸ Frames).
    #[serde(default)]
    pub routines: Vec<Routine>,
    /// The routine power-on calls once, after the `var`s' start image is
    /// written and before the start scene: the starts the lowering cannot
    /// fold, each top-level `let` kept in a cell, then each `var` (04 ▸
    /// Power-on). None when every start folds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub power_on: Option<usize>,
    /// Every suspend site, its bit its index (06 ▸ Resume: each site owns
    /// one static bit; no two sites that can run in one scene share one).
    pub suspend_sites: Vec<SuspendSite>,
    /// The scene index start-up enters.
    pub start: usize,
    /// The place `wEmitPos` holds while phase 4 runs: after every turn.
    pub phase4_place: u8,
    /// Each text literal piece's glyph numbers in the game font (09 ▸
    /// Subsetting and numbering), indexed by [`TextPiece::Lit`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub texts: Vec<Vec<u8>>,
    /// Each stored text's descriptor, numbered from 1 ([`TextDesc`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub text_descs: Vec<TextDesc>,
    /// Every used glyph, glyph number `FIRST_GLYPH + i` at index `i`: the
    /// game font's, then each declared font's ([`Program::fonts`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub font: Vec<char>,
    /// Each font's run of [`Program::font`], the game font's first; empty
    /// when the program draws in no declared font, so every glyph is the
    /// built-in game font's.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fonts: Vec<FontRun>,
    /// Each variable font a `say` types in, [`VarSayWait::font`]'s index.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub var_fonts: Vec<VarGlyphs>,
    /// The tiles texts in a variable font own, when one types.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owned: Option<OwnedTiles>,
    /// The write queue, present when the program writes to video memory.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub queue: Option<WriteQueue>,
    /// The sprites phase 6 draws, present when some kind draws a sheet
    /// whose art the host gave the lowering.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sprites: Option<Sprites>,
    /// The program's maps, a map value (a handle, a `u8`) indexing them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub maps: Vec<Map>,
    /// Each tileset a map draws, its tiles loaded at power-on with the
    /// display off at the tile its maps' `first_tile` names; empty when
    /// the host gave no art.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tile_runs: Vec<TileRun>,
    /// The tilesets scoped to scenes rather than resident, when the
    /// program's total more than the background holds
    /// ([`crate::tile_slots`]): then none of [`Program::tile_runs`] loads
    /// at power-on, and each scene's own load with the display off or
    /// stream through the queue ([`TileScopes`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tile_scopes: Option<TileScopes>,
    /// The scenes' background tile animation, when some scene whose map's
    /// tileset has an `animtiles` runs one (04 §7).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anim_tiles: Option<AnimTiles>,
    /// The pictures a `blit` draws, [`Op::Blit`]'s index.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pictures: Vec<Picture>,
    /// The canvases in declaration order, a canvas value's index (04 §7 ▸
    /// Canvases).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub canvases: Vec<Canvas>,
    /// The sprites a `stamp` draws, one entry for each sprite in the typed AST's
    /// order, by name (the sprite operand of [`CanvasDraw::Stamp`]), None for one no
    /// `stamp` names; empty when no `stamp` is in the program.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stamps: Vec<Option<StampSheet>>,
    /// Every declared palette, in the typed AST's order, when code sets
    /// `bg.pal`; [`Op::BgPal`]'s index. Empty otherwise.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub palettes: Vec<Palette>,
    /// Constant arrays (a top-level `let` of one) a computed index reads,
    /// each kept in ROM as its elements' bytes, low byte first
    /// ([`ArrayAt::Rom`]; patterns.md Errata 46).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tables: Vec<Vec<u8>>,
    /// The sound service, when the program reaches std.sound.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sound: Option<Sound>,
    /// `camera`, when the program names it (04 §7 ▸ Camera).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub camera: Option<Camera>,
    /// The cartridge its header names.
    #[serde(default, skip_serializing_if = "Cartridge::is_default")]
    pub cartridge: Cartridge,
    /// The built-in text waits' sites, [`Op::TextWaitStart`]'s index.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub text_waits: Vec<TextWait>,
    /// The `saved` vars' records and slots, when the program saves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub saves: Option<Saves>,
    /// Where each `var` keeps a reference to an actor, its address's
    /// first byte: every scene start zeroes its two bytes, so it reads
    /// `none` there, as a reference made in an earlier scene does on the
    /// interpreter (patterns.md Errata 161).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub scene_clears: Vec<u16>,
    /// The pointers, by their first byte's address, that may hold the
    /// address of a value lying across a 256-byte page (an element of a
    /// `var` past 256 bytes, or a field of one): an [`Operand::Ind`]
    /// through one carries its offset into the high byte, where any other
    /// adds it to the low byte alone (patterns.md Errata 172).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub crossing: Vec<u16>,
    /// Each owner whose field defaults the lowering cannot fold, with the
    /// routine that computes them (04 ▸ 3 ▸ Spawn at the statement: the
    /// slot's fields set, defaults then arguments): a kind's spawn routine
    /// calls it with the new slot as its base, after the folded image and
    /// before the spawner's arguments are stored; a scene's start calls it
    /// after the record's image, before its map's legend spawns.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub field_defaults: Vec<FieldDefaults>,
    /// The scenes' raster bands, when some scene names one (04 §7 ▸
    /// Raster bands).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub raster: Option<Raster>,
    /// Each parted sprite's look word, by asset index, as the layout map
    /// places its parts' bytes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub looks: Vec<Look>,
    /// The songs the program declares, in declaration order; hUGEDriver is
    /// linked only when there is one (04 §7a ▸ Music).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub songs: Vec<Song>,
}

/// An owner's computed field defaults: [`Program::field_defaults`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FieldDefaults {
    pub owner: ScriptOwner,
    /// An index of [`Program::routines`].
    pub routine: usize,
}

impl Program {
    /// The routine computing `owner`'s field defaults, if it has one.
    pub fn defaults_of(&self, owner: ScriptOwner) -> Option<usize> {
        self.field_defaults
            .iter()
            .find(|d| d.owner == owner)
            .map(|d| d.routine)
    }

    /// Whether the program's code saves, restores or asks for a save: the
    /// fact the save record's constants, its table and its glyph table are
    /// emitted for (ldh-gb saves.rs), and so the one a program's colliding
    /// glyph codes are refused under (ldh-lower program.rs, review rv230
    /// F2). A program that declares `saved` vars and never saves builds
    /// none of them.
    pub fn saves_code(&self) -> bool {
        let blocks = self
            .scripts
            .iter()
            .flat_map(|s| &s.blocks)
            .chain(self.routines.iter().flat_map(|r| &r.blocks));
        blocks.flat_map(|b| &b.ops).any(|op| {
            matches!(
                op,
                Op::Save { .. } | Op::Restore { .. } | Op::HasSave { .. }
            )
        })
    }
}

/// The write queue's visible lane (04 §7; 06 ▸ Memory layout): the
/// profile's drain figures, which are semantics, and where its bytes are
/// (`queue` and `text_buf`, symbols of [`Memory`]).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WriteQueue {
    /// B: what one drain may spend.
    pub budget: u32,
    /// E: each entry's charge beyond its length.
    pub entry: u32,
    /// H: a group header's charge.
    pub header: u32,
    /// The most tileset tiles a tick's seamless stream queues (04 §7 ▸
    /// Tile data under `seamless` ▸ The order): the drain's room, at
    /// most, and never more than this.
    pub stream_limit: u32,
    /// A parted sprite's unit's charge against B (04 §7 ▸ Sprite parts):
    /// its handler's cost, not just its copy's, in byte-equivalents.
    pub part_charge: u32,
    /// The most part units a tick's stream queues (04 §7 ▸ Sprite parts).
    pub parts_limit: u32,
    /// An entry splits where it would cross a page of this size.
    pub page: u32,
    /// The most glyphs one text writes, which `text_buf` holds.
    pub max_text: u16,
    /// Each record's bytes in the ring, the profile's (ldh-target's
    /// `QueueRing`), which the hardware layer's layouts must equal: a
    /// group header, an entry before its data, a streamer's column cell,
    /// a parted sprite's unit, a fill and the longest run it writes, and
    /// the wrap.
    pub records: QueueRecords,
}

/// The ring's record sizes, as [`WriteQueue::records`] carries them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct QueueRecords {
    pub header: u16,
    pub entry: u16,
    pub column: u16,
    pub unit: u16,
    pub fill: u16,
    pub fill_max: u16,
    pub wrap: u16,
}

pub type EventId = usize;
pub type ScriptId = usize;
pub type KindIx = usize;
pub type SceneIx = usize;
pub type SiteIx = usize;

/// Static memory: every byte the program's state takes, with a symbolic
/// name (06 ▸ Memory layout). The hardware layer's own WRAM is the
/// backend's, from [`Memory::end`] on.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Memory {
    /// Program words, `var`s, emit vectors and the scene union's records
    /// and slots, in address order.
    pub symbols: Vec<Symbol>,
    /// The scene union: one arm per scene, overlaid.
    pub union_start: u16,
    pub union_len: u16,
    /// The first byte past everything the lowering placed.
    pub end: u16,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Symbol {
    pub name: String,
    pub address: u16,
    pub bytes: u16,
}

impl Memory {
    pub fn symbol(&self, name: &str) -> Option<&Symbol> {
        self.symbols.iter().find(|s| s.name == name)
    }
}

/// A value field of an owner record or a `var`, at a static offset.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Field {
    /// The trace's name for it: `id`, `pos.x`.
    pub name: String,
    pub offset: u16,
    #[serde(with = "scalar")]
    pub ty: ldh_tables::Scalar,
    /// The value the field starts with, raw.
    pub start: i64,
    /// Whether the trace carries it: a map value (an asset) has no raw
    /// form in the trace, so the interpreter leaves it out (ldh-interp
    /// trace.rs ▸ flatten) and the layout map does too.
    pub traced: bool,
    /// A union payload field seen through its variant, for the trace
    /// alone (06 ▸ Trace format ▸ Unions): `field` names the tag in the
    /// same list. It starts nothing; its bytes are the payload's fields.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<crate::FieldWhen>,
}

/// A trail's record shape (06 ▸ Trails; patterns.md §8).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Shape {
    /// A handler whose body never waits: no record.
    D,
    /// No timed wait: 2 bytes `{ resume }`.
    R,
    /// 4 bytes `{ timer, resume }`, timer first.
    T,
}

/// What starts a trail's script.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Trigger {
    Main,
    EveryFrame,
    Every(u32),
    Press(Button),
    Release(Button),
    /// A `when c` edge handler.
    When,
    Event(EventId),
    /// `on hit K`: phase 4 enters it.
    Hit(KindIx),
    /// A `race` branch after the first, on its own record (patterns.md
    /// §8): null until its fork sets it (T12); its code is its parent
    /// trail's script's.
    Branch,
}

/// A trail's idle value: what its record holds when its owner starts and
/// between triggers (patterns.md §8 ▸ Idle trail values).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Idle {
    /// No record.
    None,
    /// Resume null (hi 0).
    Null,
    /// Resume at this block of the trail's script, timer 0.
    Block(BlockId),
    /// Resume at the entry with the timer at this count: N + 1 for `every
    /// N`, since the walk counts it at the owner's first turn and the
    /// first firing is N ticks after that turn (04 §3).
    Timer(u16),
}

/// One trail of an owner: a handler or the main script.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Trail {
    /// `main`, or the handler's trigger as written (`on press a`).
    pub name: String,
    pub trigger: Trigger,
    pub shape: Shape,
    /// The record's offset in the owner record; None for a D handler.
    pub record: Option<u16>,
    /// Whether 2 bytes of raise link sit directly before the record
    /// (patterns.md §8 ▸ The raise link).
    pub link: bool,
    pub idle: Idle,
    pub script: ScriptId,
    /// Whether this trail can kill its own slot (CW_KILL follows it).
    pub kills_self: bool,
    /// The suspend sites its script holds itself.
    pub sites: Vec<SiteIx>,
    /// The suspend sites it can reach only through an `emit`.
    pub sites_by_emit: Vec<SiteIx>,
    /// The bits whose suspension freezes this trail, in the second walk
    /// and at an `emit`'s entry (04 §5).
    pub frozen_by: Vec<SiteIx>,
    /// The pooled `others` sites in this trail's script, every one it
    /// holds (empty: no test): while any of their bits is set, the second
    /// walk's owner test runs the script only in the issuing slot.
    pub owner_test: Vec<SiteIx>,
    /// The trail's place in the walk, which `wEmitPos` holds at its turn.
    pub place: u8,
    /// For a `race` branch's trail, its race's parent trail: when the
    /// branch wins ([`super::Term::Rejoin`]), the walk goes back to that
    /// trail's turn, where the join runs (patterns.md Errata 35).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rejoin: Option<usize>,
    /// The block of its script that runs the `finally` bodies of the
    /// statements it has not ended, and returns: phase 5 calls it, with
    /// the owner's base, when a kill frees the slot or a scene change ends
    /// the scene (patterns.md Errata 179).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub abort: Option<BlockId>,
    /// A `when` handler's block that evaluates its condition and keeps
    /// it as its last value, and returns: the walk calls it after a turn
    /// that found the handler busy (04 ▸ 3: a waiting `when` handler still
    /// tracks its edge; patterns.md Errata 181).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub track: Option<BlockId>,
}

/// An actor kind's one layout, shared by every scene it lives in.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Kind {
    pub name: String,
    /// The kind byte of a live slot, 1 to 63.
    pub id: u8,
    pub record_size: u16,
    /// The root `Actor` fields and the kind's own, at their offsets.
    pub fields: Vec<Field>,
    pub trails: Vec<Trail>,
    pub frame_offset: u16,
    pub frame_size: u16,
    /// The collision box phase 4 tests.
    pub hitbox: Hitbox,
    /// The kind's walk (patterns.md §9 ▸ `<Kind>_walk`).
    pub walk: Vec<KindStep>,
    /// Its sprite's animations, which phase 6's step runs.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub anims: Vec<Anim>,
    /// The bits whose suspension stops the kind's animation (04 ▸ 7 ▸
    /// Animation): every site that freezes the kind, but those of its
    /// `main` script, whose issuer keeps animating. A kind with no `main`
    /// is frozen by every site that names it, its handlers' own included.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub anim_frozen_by: Vec<SiteIx>,
    /// A pooled kind's `main` sites: while one is set, only the slot that
    /// issued it animates (the trail's `owner_test`, for the animation).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub anim_owner_test: Vec<SiteIx>,
}

/// A kind's collision box, in whole pixels from the floor of its
/// position (04 ▸ 3's phase 4; 05 ▸ PG-2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hitbox {
    pub x: i16,
    pub y: i16,
    pub w: u16,
    pub h: u16,
}

/// One step of a kind's walk.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KindStep {
    /// The trail's shape at its offset: CW_D, CW_R or CW_T.
    Trail(usize),
    /// CW_KILL: leave the slot's walk once it is killed.
    KillTest,
    /// CW_SUSP at the statement: leave the walk when a bit is set, or
    /// jump into the kind's second walk at the same point.
    FreezeTest {
        sites: Vec<SiteIx>,
        into_second: bool,
    },
}

/// A scene: its owner record, its slots, its walk and its dispatches.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Scene {
    pub name: String,
    /// The scene id byte, the record's `+0`.
    pub id: u8,
    /// The owner record's address (the union's start).
    pub record: u16,
    pub record_size: u16,
    pub fields: Vec<Field>,
    pub trails: Vec<Trail>,
    pub frame_offset: u16,
    pub frame_size: u16,
    /// The slot groups this scene's arm holds ([`Program::groups`]), kinds
    /// in declaration order.
    pub groups: Vec<usize>,
    /// Phase 3 (patterns.md §9 ▸ `Phase3_<scene>`).
    pub walk: Vec<WalkStep>,
    /// Whether a suspend site can run in this scene: phase 3 opens with
    /// CW_SUSP and a second walk exists.
    pub suspends: bool,
    /// Whether any `emit` in this scene marks a raise, so RAISE_UNMARK
    /// follows phase 3.
    pub raise_marks: bool,
    pub dispatches: Vec<Dispatch>,
    /// Phase 4's `on hit` handlers, in walk order.
    pub hits: Vec<HitEntry>,
    /// The union bytes the scene change clears before this scene starts.
    pub clear_len: u16,
    /// The scene's `map` setting, shown and spawned from at its start.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub map: Option<ShownMap>,
    /// `hud top N`'s N: the window shows the fixed layer's top rows,
    /// split at line 8N − 1 (06 ▸ Window and sprites at a split); 0 for a
    /// scene with no HUD.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub hud_rows: u8,
    /// The screen rows the window shows, bit r for row r: the fixed
    /// layer's declared rows (a top HUD's and its overlay's, a bottom
    /// HUD's, the `messages` box's; ldh-target's `FixedLayer::rows`). Each
    /// run of rows is a window segment, entered and left by an LYC split
    /// (04 §7; 06 ▸ Window and sprites at a split), and the fixed layer's
    /// row r is the window map's row of the shown rows above it, since the
    /// window's line counter runs only while it shows (patterns.md Errata
    /// 112, 229); 0 for none.
    #[serde(default, skip_serializing_if = "is_zero32")]
    pub window_rows: u32,
    /// The scene's `sprites cycle`, when it declares one and the program
    /// draws sprites; None otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cycle: Option<SpriteCycle>,
}

fn is_zero(n: &u8) -> bool {
    *n == 0
}

fn is_zero32(n: &u32) -> bool {
    *n == 0
}

impl Scene {
    /// The window map's row that shows the fixed layer's screen row `row`
    /// ([`Scene::window_rows`]), None for a row the window does not show.
    pub fn window_row(&self, row: u16) -> Option<u16> {
        window_row(self.window_rows, row)
    }
}

/// The window map's row of screen row `row` for a window showing `rows`
/// (bit r for row r): how many shown rows are above it, None where it is
/// not shown.
pub fn window_row(rows: u32, row: u16) -> Option<u16> {
    let bit = 1u32.checked_shl(u32::from(row))?;
    (rows & bit != 0).then(|| (rows & (bit - 1)).count_ones() as u16)
}

/// A kind's slots: a pool, or a single actor's one slot.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SlotGroup {
    pub kind: KindIx,
    /// The pool's name; None for a single actor.
    pub pool: Option<String>,
    /// Each slot's address, in index order.
    pub slots: Vec<u16>,
    /// The trace's slot index of the first slot (a kind's slots number
    /// from 0 across its pools in declaration order).
    pub first_index: usize,
    /// The scenes whose arm holds the group.
    pub scenes: Vec<SceneIx>,
    /// A `recycle` pool's spawn order, for one a spawn statement can fill:
    /// the address of its count byte, followed by the members' slot
    /// indices, oldest first, in one page (04 ▸ 3 ▸ Recycling pools). A
    /// spawn into the full pool replaces the first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order: Option<u16>,
}

/// One step of a scene's phase 3.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WalkStep {
    /// A trail of the scene's own record.
    SceneTrail(usize),
    /// Each slot of a group ([`Program::groups`]): the slot test, then the
    /// kind's walk.
    Slots(usize),
    /// CW_SUSP at the statement after the step before (after each slot,
    /// when that step is [`WalkStep::Slots`]).
    FreezeTest {
        sites: Vec<SiteIx>,
        into_second: bool,
    },
}

/// Where an owner's record is, for a dispatch entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OwnerAt {
    Scene,
    Slot { kind: KindIx, address: u16 },
}

/// One scene's dispatch of one event (06 ▸ Events): its entries in order.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Dispatch {
    pub event: EventId,
    pub entries: Vec<Entry>,
}

/// One handler entry of a dispatch.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub owner: OwnerAt,
    /// The trail's index in its owner's trails.
    pub trail: usize,
    pub script: ScriptId,
    /// The suspend bits whose suspension keeps this entry out.
    pub freeze: Vec<SiteIx>,
    pub raise: Raise,
    /// Whether the raise pushes the record's link on the raise chain.
    pub mark: bool,
    /// The `wait until` blocks the raise must tell apart from a yield or
    /// a `wait press`, when this entry can leave either.
    pub until_blocks: Vec<BlockId>,
}

/// Whether an entry raises the record it leaves waiting (patterns.md ▸ K8
/// raise; Errata 9).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Raise {
    Never,
    Always,
    /// Ahead when `wEmitPos` is below `place`, or, in the same kind
    /// (`wEmitPos` within `kind_places`), when the emitter's slot comes
    /// before the entered one, or is it and `wEmitPos` is below `place`.
    Compare {
        place: u8,
        kind_places: Option<(u8, u8)>,
    },
}

/// One `on hit` handler phase 4 enters.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HitEntry {
    pub kind: KindIx,
    pub trail: usize,
    pub target: KindIx,
    pub freeze: Vec<SiteIx>,
}

/// A suspend site (T16).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SuspendSite {
    /// `wSuspend`'s bit: byte `bit / 8`, bit `bit % 8`.
    pub bit: u8,
    pub others: bool,
    pub script: ScriptId,
    /// A pooled owner's `others` site stores its slot in `wSuspOwner`.
    pub pooled: bool,
}

/// A lowered script: a handler body or a main script, as blocks.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Script {
    /// `Kind.on ping`, `W.main`: unique across the program.
    pub name: String,
    pub owner: ScriptOwner,
    pub trail: usize,
    pub entry: BlockId,
    pub blocks: Vec<Block>,
}

/// A `proc` or `fn` lowered once, for K1's `call`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Routine {
    /// The callable's name, qualified for a std member (`platformer.step`).
    pub name: String,
    pub entry: BlockId,
    pub blocks: Vec<Block>,
    /// Its static frame (06 ▸ Frames), which its own body, its callers'
    /// stores and `ret` reads touch, and which a callee may write by name
    /// (ldh-opt specialize.rs ▸ place, live.rs ▸ call_exits): None for a
    /// routine whose state is not such a frame (the effect player's words).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frame: Option<FrameSpan>,
    /// The address of its first parameter's two-byte pointer slot, when the
    /// first parameter arrives by address (an `inout`, actor, record, vector
    /// or array): a frame-layout fact the backend's first-pointer-in-HL
    /// convention reads (ldh-gb hlargs.rs; step 4.7). Parameters are laid out
    /// first in declaration order (frames.rs), so this is the frame's first
    /// two bytes. None when the first parameter is a scalar or there is none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_ptr: Option<u16>,
}

/// A routine's static frame: `bytes` bytes from `address`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FrameSpan {
    pub address: u16,
    pub bytes: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScriptOwner {
    Kind(KindIx),
    Scene(SceneIx),
}
