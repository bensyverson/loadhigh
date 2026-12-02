//! Declarations and the program (design part 12 ▸ The core language,
//! Declarations; ▸ The typed AST 7: each kind's fields with types, the
//! root `Actor` fields included, pool capacities, actor sizes, table
//! contents and asset handles).

use super::expr::Expr;
use super::origin::Origin;
use super::stmt::{Binder, Body, Mutability};
use super::ty::{
    AssetId, AssetKind, EventId, FieldIx, KindId, ProtocolId, RasterId, RecordId, SceneId, Type,
};
use crate::input::Button;
use ldh_target::Target;

/// A checked program: every declaration, each list indexed by its id type.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Program {
    pub game: Option<Game>,
    pub enums: Vec<EnumDecl>,
    pub unions: Vec<UnionDecl>,
    pub records: Vec<RecordDecl>,
    pub protocols: Vec<ProtocolDecl>,
    pub kinds: Vec<KindDecl>,
    pub scenes: Vec<SceneDecl>,
    pub globals: Vec<GlobalDecl>,
    pub rngs: Vec<RngDecl>,
    pub tables: Vec<TableDecl>,
    pub assets: Vec<AssetDecl>,
    pub callables: Vec<CallableDecl>,
    pub pools: Vec<PoolDecl>,
    pub events: Vec<EventDecl>,
    pub rasters: Vec<RasterDecl>,
    pub tests: Vec<TestDecl>,
    /// The tile property names `TileProps` has, each a `bool`.
    pub tile_props: Vec<String>,
    /// `start NAME`.
    pub start: Option<SceneId>,
    /// Whether the checker accepted the program: only an accepted tree is
    /// run or lowered, and only a refused one may hold an Error node.
    pub verdict: Verdict,
}

/// The checker's verdict on a program (part 12 ▸ The typed AST, Revision
/// 960): every program that parses has a tree, and a refused one holds an
/// Error node wherever typing failed. Refused until the checker says
/// otherwise, so a tree nobody judged is never run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Verdict {
    /// No error: the tree holds no Error node, and an executor may run it.
    Accepted,
    /// The checker reported an error, or typing failed somewhere.
    #[default]
    Refused,
}

impl Program {
    /// Whether an executor may run or lower this tree: the checker
    /// accepted it.
    pub fn runnable(&self) -> bool {
        self.verdict == Verdict::Accepted
    }
}

/// `game NAME { target: dmg, edition: 1, … }`, the manifest: each setting
/// a part designs, as the checker validated it (07 ▸ the manifest; 05 ▸
/// Text and font).
#[derive(Clone, Debug, PartialEq)]
pub struct Game {
    pub name: String,
    pub origin: Origin,
    /// `target:`, or the default target where the manifest names none.
    pub target: Target,
    /// `edition:`, where written.
    pub edition: Option<u32>,
    /// `rom:`, the cartridge layout, or MBC5 where the manifest names none
    /// (06 ▸ Banking; rulings ▸ Eighty-fifth round 1).
    pub rom: ldh_target::RomLayout,
    /// `sram:`, a byte count from the target's cartridge sizes.
    pub sram: Option<u32>,
    /// `save_slots:`, the save RAM's slot count, 1 to 255 (05 ▸ Save/SRAM;
    /// rulings ▸ Hundred-ninth round 1); none where unwritten, the build
    /// then deriving the count from its saved set ([`crate::sav::Layout`]).
    pub save_slots: Option<u8>,
    /// `font:`, the fixed font that replaces the built-in one.
    pub font: Option<AssetId>,
    /// `title:`, the cartridge header's title as written: printable ASCII
    /// of at most [`TITLE_MAX`] (D-TITLE); none where unwritten.
    pub title: Option<String>,
}

/// The most characters the header's title holds: `$0134` to `$0142`,
/// `$0143` being the CGB flag.
pub const TITLE_MAX: usize = 15;

impl Game {
    /// The title the cartridge header carries: `title:`, else the `game`
    /// name uppercased and cut at [`TITLE_MAX`] (06 ▸ Banking ▸ The
    /// header's title). A name is ASCII, as the lexer reads one.
    pub fn header_title(&self) -> String {
        match &self.title {
            Some(title) => title.clone(),
            None => self
                .name
                .chars()
                .take(TITLE_MAX)
                .collect::<String>()
                .to_ascii_uppercase(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct EnumDecl {
    pub name: String,
    pub origin: Origin,
    pub members: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct UnionDecl {
    pub name: String,
    pub origin: Origin,
    pub variants: Vec<VariantDecl>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct VariantDecl {
    pub name: String,
    pub origin: Origin,
    pub fields: Vec<FieldDecl>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RecordDecl {
    pub name: String,
    pub origin: Origin,
    pub fields: Vec<FieldDecl>,
}

/// A field: of a record, a payload, a protocol, a kind or a scene. Its
/// default is elaborated once, in the declaration's scope.
#[derive(Clone, Debug, PartialEq)]
pub struct FieldDecl {
    pub name: String,
    pub origin: Origin,
    pub ty: Type,
    pub default: Option<Expr>,
}

/// A protocol: its own fields, then the root `Actor` fields.
#[derive(Clone, Debug, PartialEq)]
pub struct ProtocolDecl {
    pub name: String,
    pub origin: Origin,
    pub fields: Vec<FieldDecl>,
}

/// An actor kind or a scene: what a bare field name and `self` refer to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Owner {
    Kind(KindId),
    Scene(SceneId),
}

/// An actor kind (an owner).
#[derive(Clone, Debug, PartialEq)]
pub struct KindDecl {
    pub name: String,
    pub origin: Origin,
    /// The actor's size, `16x16`.
    pub size: Size,
    pub hitbox: Option<Hitbox>,
    pub sprite: Option<AssetId>,
    /// Every field an actor of this kind has: its own in declaration order,
    /// then each root `Actor` field it does not declare (whose origin is
    /// hidden, [`super::Hidden::Implied`]).
    pub fields: Vec<KindField>,
    pub conforms: Vec<Conformance>,
    pub handlers: Vec<Handler>,
    pub script: Body,
}

/// A kind's field, and which root `Actor` field it is, if one.
#[derive(Clone, Debug, PartialEq)]
pub struct KindField {
    pub decl: FieldDecl,
    pub root: Option<RootField>,
}

/// The fields of the root protocol `Actor`, which every kind has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RootField {
    Pos,
    Frame,
    Flip,
    Pal,
    Visible,
    Anim,
}

impl RootField {
    pub const ALL: [RootField; 6] = [
        RootField::Pos,
        RootField::Frame,
        RootField::Flip,
        RootField::Pal,
        RootField::Visible,
        RootField::Anim,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            RootField::Pos => "pos",
            RootField::Frame => "frame",
            RootField::Flip => "flip",
            RootField::Pal => "pal",
            RootField::Visible => "visible",
            RootField::Anim => "anim",
        }
    }
}

/// A protocol a kind conforms to, and which of the kind's fields each of
/// the protocol's fields is (in the protocol's order).
#[derive(Clone, Debug, PartialEq)]
pub struct Conformance {
    pub protocol: ProtocolId,
    pub fields: Vec<FieldIx>,
}

/// Across and down: pixels, but for a picture's size in tiles
/// (`AssetData::Picture`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Size {
    pub width: u16,
    pub height: u16,
}

/// `hitbox WxH at (x, y)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hitbox {
    pub size: Size,
    pub at: Option<(i16, i16)>,
}

/// A scene (an owner).
#[derive(Clone, Debug, PartialEq)]
pub struct SceneDecl {
    pub name: String,
    pub origin: Origin,
    pub allow_tear: bool,
    pub settings: Vec<SceneSetting>,
    pub fields: Vec<FieldDecl>,
    pub handlers: Vec<Handler>,
    pub script: Body,
}

/// A scene's settings.
#[derive(Clone, Debug, PartialEq)]
pub enum SceneSetting {
    /// `map e`, `e` of type map: a map asset's name, or an element of an
    /// array of maps, `map LEVELS[n]`.
    Map(Expr),
    /// `hud top 1 overlay 9..11`: the edge, the row count, and a top
    /// HUD's overlay as (first row, rows), the rows its second window
    /// segment shows (rulings ▸ Eighty-ninth round 1, question 570).
    Hud {
        edge: Edge,
        rows: u8,
        overlay: Option<(u8, u8)>,
    },
    Messages {
        rows: u8,
        at_row: u8,
        font: Option<AssetId>,
    },
    /// `sprites cycle keep A, B`.
    SpritesCycle {
        keep: Vec<KindId>,
    },
    /// `voices all` (None) or `voices pulse2, noise`.
    Voices(Option<Vec<Voice>>),
    Raster(RasterId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    Top,
    Bottom,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Voice {
    Pulse1,
    Pulse2,
    Wave,
    Noise,
}

/// A handler (04:17, 04:28): its trigger, its `when`, and its body.
#[derive(Clone, Debug, PartialEq)]
pub struct Handler {
    pub origin: Origin,
    pub trigger: Trigger,
    pub when: Option<Expr>,
    pub body: Body,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Trigger {
    Press(Button),
    Release(Button),
    /// `on hit K as b`, the binder in the handler's body.
    Hit {
        target: HitTarget,
        binder: Option<Binder>,
    },
    /// `on E(a, b)`, one binder per payload value.
    Event {
        event: EventId,
        binders: Vec<Binder>,
    },
    /// `every frame`: fires in every tick, its owner's first included.
    EveryFrame,
    /// `every n` frames: first fires n ticks after its owner starts (04 ▸
    /// 3), so `every 1` is not `every frame` (part 12 Revision 36).
    Every(u32),
    When(Expr),
}

/// What `on hit` names: a kind, or a protocol (any kind that conforms).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HitTarget {
    Kind(KindId),
    Protocol(ProtocolId),
}

/// A top-level `let` with a type, or a `var`.
#[derive(Clone, Debug, PartialEq)]
pub struct GlobalDecl {
    pub name: String,
    pub origin: Origin,
    pub ty: Type,
    pub mutability: Mutability,
    pub value: Option<Expr>,
    pub saved: bool,
}

/// `rng NAME seeded N`.
#[derive(Clone, Debug, PartialEq)]
pub struct RngDecl {
    pub name: String,
    pub origin: Origin,
    pub seed: Option<u16>,
}

/// A table: its row record, the columns written, and its rows.
#[derive(Clone, Debug, PartialEq)]
pub struct TableDecl {
    pub name: String,
    pub origin: Origin,
    pub record: RecordId,
    pub columns: Vec<FieldIx>,
    pub rows: Vec<TableRow>,
}

/// A row: its name, if written, and one cell per column.
#[derive(Clone, Debug, PartialEq)]
pub struct TableRow {
    pub name: Option<String>,
    pub origin: Origin,
    pub cells: Vec<Expr>,
}

/// An asset handle. The asset's contents are the asset pipeline's.
#[derive(Clone, Debug, PartialEq)]
pub struct AssetDecl {
    pub name: String,
    pub origin: Origin,
    pub kind: AssetKind,
    /// The file it is read from, where it names one.
    pub path: Option<String>,
    /// A sprite's frames, or a tileset's tile kinds, by name in declaration
    /// order: a frame's or tile kind's index is its position (03 ▸ Tile
    /// kinds and frames are values typed by their asset).
    pub members: Vec<String>,
    /// A sprite's animations' names, in name order: an [`AnimIx`].
    ///
    /// [`AnimIx`]: super::AnimIx
    pub anims: Vec<String>,
    /// A sprite's parts, in declaration order: a [`super::Name::Part`]'s
    /// index (03 ▸ A sprite's parts).
    pub parts: Vec<PartDecl>,
    /// What the program reads from it as it runs: a sprite's animations, a
    /// tileset's properties, a map's cells and legend spawns.
    pub data: super::AssetData,
}

/// A part of a sprite, `part hat (…)`: its name and its enum (`lead.Hat`,
/// in [`super::Program::enums`], its variants that enum's members).
#[derive(Clone, Debug, PartialEq)]
pub struct PartDecl {
    pub name: String,
    pub ty: super::EnumId,
    /// Its sheet's file as written in `from`, quotes taken off; None for
    /// the first part, whose variants are the rows of the sprite's own
    /// sheet (09 ▸ Sprite parts). The asset pipeline reads it (question
    /// 541's rule: the typed AST carries each declaration's file).
    pub path: Option<String>,
    /// Its `shift` rules, none for the first part (04 §7 ▸ Sprite parts,
    /// shifts): where the part moves, per frame, under each variant of the
    /// first part. The build applies them when it composes the part's
    /// units (ldh-assets parts.rs).
    pub shifts: Vec<ShiftDecl>,
}

/// One `shift` of a later part: while variant `when` of the sprite's first
/// part is worn, the part is drawn `frames`' offsets from where its sheet
/// has it, in those frames, except its variants `except`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShiftDecl {
    /// The first part's variant that keys the rule.
    pub when: u16,
    /// A frame's index and its offset, right and down in pixels; a frame
    /// not listed is not moved.
    pub frames: Vec<FrameShift>,
    /// The part's own variants the rule leaves where they are.
    pub except: Vec<u16>,
}

/// A frame's offset in a [`ShiftDecl`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameShift {
    pub frame: u16,
    pub dx: i16,
    pub dy: i16,
}

/// A `fn`, `proc` or `task`.
#[derive(Clone, Debug, PartialEq)]
pub struct CallableDecl {
    pub name: String,
    pub origin: Origin,
    pub kind: CallableKind,
    pub params: Vec<Param>,
    /// `Unit` where none is written.
    pub returns: Type,
    pub body: Body,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CallableKind {
    Fn,
    Proc,
    Task,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Param {
    pub name: String,
    pub origin: Origin,
    pub ty: Type,
    pub pass: Pass,
    pub default: Option<Expr>,
}

/// By value or `inout`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pass {
    Value,
    Inout,
}

/// A top-level pool: its kind and capacity (a constant already followed).
#[derive(Clone, Debug, PartialEq)]
pub struct PoolDecl {
    pub name: String,
    pub origin: Origin,
    pub kind: KindId,
    pub capacity: u16,
    pub recycle: bool,
}

/// An event and its payload types, inferred from its `emit`s (part 12 ▸
/// Inference that stays).
#[derive(Clone, Debug, PartialEq)]
pub struct EventDecl {
    pub name: String,
    pub origin: Origin,
    pub payload: Vec<Type>,
}

/// `raster NAME target { lines A..B: e … }`.
#[derive(Clone, Debug, PartialEq)]
pub struct RasterDecl {
    pub name: String,
    pub origin: Origin,
    pub target: RasterTarget,
    pub bands: Vec<Band>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RasterTarget {
    ScrollX,
    ScrollY,
    Show,
}

/// `lines from..to: value`, half-open.
#[derive(Clone, Debug, PartialEq)]
pub struct Band {
    pub origin: Origin,
    pub from: u8,
    pub to: u8,
    pub value: Expr,
}

/// `test NAME "what" in Scene { … }`.
#[derive(Clone, Debug, PartialEq)]
pub struct TestDecl {
    pub name: String,
    pub origin: Origin,
    pub description: String,
    pub scene: Option<SceneId>,
    pub body: Body,
}
