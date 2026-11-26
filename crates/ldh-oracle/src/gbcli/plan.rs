//! The boundary protocol as data (`project/design/trace.md` ▸ Boundary
//! protocol): what each request reads, and (in decode.rs) how its bytes
//! decode into a trace record. No process is spawned here, so all of it is
//! tested without gbcli.

use std::collections::{BTreeMap, BTreeSet};

use gbcli_protocol::{ApuWriteLine, AudioArgs, KeyEvent, RunArgs, WriteArg, WriteKind};
use ldh_ir::{
    CanvasRecord, DisplayRead, FieldType, FieldWhen, Layout, LayoutItem, Poke, RawValue,
    SCENE_STARTS, TraceRecord, TrailAddresses,
};

use super::blocks::{Block, blocks};
use super::drain::{self, Counter, DisplayFieldRead};
use super::{HarnessError, Symbols};
use crate::compare::{FieldValue, flatten};
use crate::{Scope, owner_of};

/// The frames a boundary may take: a tick that runs longer fails its
/// request as `HarnessError::TickTooLong` (trace.md ▸ Boundary protocol 2).
/// Generous on purpose: a world grown in one tick took about 95 frames and
/// is slow, not hung; the bound only has to end a true hang, which takes
/// well under a second.
pub(super) const BOUNDARY_FRAMES: u64 = 120;
/// The frames the ROM may take to reach `$ready`.
const READY_FRAMES: u64 = 600;

/// One layout's reads and decoding, against one ROM's symbols.
#[derive(Clone, Debug)]
pub struct Plan {
    pub(super) fields: Vec<FieldRead>,
    ticks: TickCounter,
    ready: Option<String>,
    /// Each live-tested actor and its kind byte.
    pub(super) live: Vec<(String, u16)>,
    pub(super) pools: Vec<(String, Vec<String>)>,
    pub(super) trails: Vec<TrailRead>,
    excluded: Vec<(String, String)>,
    /// `$display`'s fields, read after the drain that applies the tick's
    /// frame.
    pub(super) display: Vec<DisplayFieldRead>,
    /// `$measured`'s counters.
    pub(super) measured: Vec<(Counter, u16)>,
    /// `$sound`: the sound step's code, from and up to, whose writes are
    /// a record's `sound`.
    pub(super) sound: Option<(u16, u16)>,
    /// `$scoped`: each path or prefix, and a scene it is compared in, once
    /// per scene its entry lists.
    scoped: Vec<(String, String)>,
    pub(super) symbols: Symbols,
    /// A banked ROM's bank shadow, read last, so each trail's resume
    /// point is named in the bank mapped at the boundary.
    pub(super) bank: Option<u16>,
    /// The runs of adjacent fields read as blocks of memory, in field
    /// order.
    pub(super) blocks: Vec<Block>,
    /// `$canvases`: each canvas's buffer and dirty bits, read as blocks
    /// after the boundary's run.
    pub(super) canvases: Vec<CanvasRead>,
}

/// One canvas's state as a boundary reads it: `bytes` of buffer from
/// `buffer`, and the dirty bits of `tiles` tiles from `dirty`.
#[derive(Clone, Debug)]
pub(super) struct CanvasRead {
    pub(super) name: String,
    pub(super) buffer: u16,
    pub(super) bytes: u16,
    pub(super) dirty: u16,
    pub(super) tiles: u16,
}

impl CanvasRead {
    /// The record's paths for it.
    pub(super) fn paths(&self) -> [String; 2] {
        [
            format!("canvases.{}.dirty", self.name),
            format!("canvases.{}.sum", self.name),
        ]
    }

    /// The dirty bits' bytes.
    pub(super) fn dirty_bytes(&self) -> u16 {
        self.tiles.div_ceil(8)
    }

    /// The record of a buffer and dirty bits as read.
    pub(super) fn record(&self, buffer: &[u8], dirty: &[u8]) -> CanvasRecord {
        let marked = (0..usize::from(self.tiles))
            .filter(|t| dirty.get(t / 8).is_some_and(|b| b & (1 << (t % 8)) != 0))
            .count();
        CanvasRecord {
            dirty: marked as u16,
            sum: ldh_ir::canvas::sum(buffer),
        }
    }
}

#[derive(Clone, Debug)]
pub(super) struct FieldRead {
    pub(super) path: String,
    pub(super) ty: FieldType,
    pub(super) at: u16,
    /// A union payload field's variant: read into the record only while
    /// its tag's path is in it and reads the variant (06 ▸ Trace format
    /// ▸ Unions).
    pub(super) when: Option<FieldWhen>,
    /// Whether a later field waits on this one (it is a union's tag).
    pub(super) tag: bool,
}

#[derive(Clone, Copy, Debug)]
enum TickCounter {
    U16(u16),
    U32(u16),
}

/// One trail's resume point: two bytes, hi then lo.
#[derive(Clone, Debug)]
pub(super) struct TrailRead {
    pub(super) owner: String,
    /// The trail's key in the record's `at`: its index in a list, its
    /// name in a named map (S0's form), or in the owner `scene`'s map the
    /// scene it belongs to (`*` for any other; S2's form).
    pub(super) key: String,
    /// For the owner `scene`'s map: the key names a scene, read only while
    /// that scene runs, or is `*`.
    pub(super) by_scene: bool,
    at: u16,
}

pub(super) fn width(ty: &FieldType) -> usize {
    match ty {
        FieldType::Scalar(s) => s.bytes(),
        FieldType::Enum(_) => 1,
    }
}

pub(super) fn layout(why: impl Into<String>) -> HarnessError {
    HarnessError::Layout(why.into())
}

/// The index of the tag a payload's link at `field` names, given the
/// links `above` it in the payload's chain. Twins of one path (a nested
/// union under two outer variants) may share an address, so they are told
/// apart by the links above them: the tag is the latest
/// field at `field` whose own links all appear in `above`, the most
/// specific such one. A layout whose chains do not repeat the outer links
/// (a hand-written one) names no twin, so the latest field at `field`.
fn tag_index(fields: &[FieldRead], field: &str, above: &[(&str, u8)]) -> Option<usize> {
    let at = |f: &FieldRead| f.path == field;
    let under = |f: &FieldRead| {
        f.when
            .as_ref()
            .is_none_or(|w| w.chain().all(|l| above.contains(&l)))
    };
    let own = |f: &FieldRead| f.when.as_ref().map_or(0, |w| w.chain().count());
    (0..fields.len())
        .filter(|&i| at(&fields[i]) && under(&fields[i]))
        .max_by_key(|&i| (own(&fields[i]), i))
        .or_else(|| (0..fields.len()).rev().find(|&i| at(&fields[i])))
}

/// Whether the record has a place for `path`.
fn known_path(path: &str) -> bool {
    const PREFIXES: [&str; 6] = [
        "vars.",
        "scene_fields.",
        "pools.",
        "rng.",
        "maps.",
        "actors.",
    ];
    matches!(
        path,
        "ticks" | "scene" | "camera.x" | "camera.y" | "music.song" | "music.state"
    ) || look_parts(path).is_some()
        || (PREFIXES.iter().any(|p| path.starts_with(p))
            && (!path.starts_with("actors.") || owner_parts(path).is_some()))
}

/// A sprite part's path, `stream.sprites.<sprite>.variants.<part>` (06 ▸
/// Trace format ▸ Streaming in the trace), as its sprite and part.
pub(super) fn look_parts(path: &str) -> Option<(&str, &str)> {
    let (sprite, part) = path
        .strip_prefix("stream.sprites.")?
        .split_once(".variants.")?;
    (!sprite.is_empty() && !part.is_empty() && !part.contains('.')).then_some((sprite, part))
}

/// An actor path's kind and slot.
pub(super) fn owner_parts(path: &str) -> Option<(&str, u8)> {
    actor_parts(owner_of(path)?)
}

/// An actor's (`actors.Kind[slot]`) kind and slot.
pub(super) fn actor_parts(owner: &str) -> Option<(&str, u8)> {
    let inner = owner.strip_prefix("actors.")?.strip_suffix(']')?;
    let (kind, slot) = inner.split_once('[')?;
    Some((kind, slot.parse().ok()?))
}

impl Plan {
    /// Resolves every address `layout` names through `symbols`.
    pub fn new(layout_map: &Layout, symbols: &Symbols) -> Result<Plan, HarnessError> {
        let mut fields: Vec<FieldRead> = Vec::new();
        let mut ready = None;
        let mut live = Vec::new();
        let mut pools = Vec::new();
        let mut trails = Vec::new();
        let mut excluded = Vec::new();
        let mut display = Vec::new();
        let mut measured = Vec::new();
        let mut sound = None;
        let mut scoped = Vec::new();
        let mut canvases = Vec::new();
        for item in &layout_map.items {
            match item {
                LayoutItem::Field { path, spec } => {
                    if !known_path(path) {
                        return Err(layout(format!("`{path}` is not a trace path")));
                    }
                    if path.starts_with("camera.") && !drain::camera_type(&spec.ty) {
                        return Err(layout(format!(
                            "`{path}` is {}; the camera holds a number",
                            spec.ty
                        )));
                    }
                    if path.starts_with("music.") && !matches!(spec.ty, FieldType::Enum(_)) {
                        return Err(layout(format!(
                            "`{path}` is {}; the music holds a name (an enum)",
                            spec.ty
                        )));
                    }
                    if look_parts(path).is_some() && !matches!(spec.ty, FieldType::Enum(_)) {
                        return Err(layout(format!(
                            "`{path}` is {}; a part holds one of its variants (an enum)",
                            spec.ty
                        )));
                    }
                    if let Some(w) = &spec.when {
                        let links: Vec<(&str, u8)> = w.chain().collect();
                        for (k, &(field, _)) in links.iter().enumerate() {
                            let Some(i) = tag_index(&fields, field, &links[..k]) else {
                                return Err(layout(format!(
                                    "`{path}` waits on `{field}`, which no field before it names"
                                )));
                            };
                            fields[i].tag = true;
                        }
                    }
                    fields.push(FieldRead {
                        path: path.clone(),
                        ty: spec.ty.clone(),
                        at: symbols.resolve(&spec.address)?,
                        when: spec.when.clone(),
                        tag: false,
                    });
                }
                LayoutItem::Ready(r) => ready = Some(r.clone()),
                LayoutItem::Live(m) => {
                    for (owner, a) in m.iter() {
                        if actor_parts(owner).is_none() {
                            return Err(layout(format!(
                                "`$live` tests `{owner}`, which is not an actor (`actors.Kind[slot]`)"
                            )));
                        }
                        live.push((owner.to_owned(), symbols.resolve(a)?));
                    }
                }
                LayoutItem::Pools(m) => {
                    pools.extend(m.iter().map(|(n, o)| (n.to_owned(), o.clone())));
                }
                LayoutItem::At(m) => {
                    for (owner, spec) in m.iter() {
                        match spec {
                            TrailAddresses::List(list) => {
                                for (i, a) in list.iter().enumerate() {
                                    trails.push(TrailRead {
                                        owner: owner.to_owned(),
                                        key: i.to_string(),
                                        by_scene: false,
                                        at: symbols.resolve(a)?,
                                    });
                                }
                            }
                            TrailAddresses::Named(named) => {
                                // S2's form keys the owner `scene`'s map by
                                // scene; S0's, any other owner's, by trail.
                                for (key, a) in named.iter() {
                                    trails.push(TrailRead {
                                        owner: owner.to_owned(),
                                        key: key.to_owned(),
                                        by_scene: owner == "scene",
                                        at: symbols.resolve(a)?,
                                    });
                                }
                            }
                        }
                    }
                }
                LayoutItem::Excluded(m) => {
                    excluded.extend(m.iter().map(|(p, why)| (p.to_owned(), why.clone())));
                }
                LayoutItem::Note { .. } => {}
                LayoutItem::Display(m) => {
                    for (name, spec) in m.iter() {
                        display.push(drain::display_field(name, spec, symbols)?);
                    }
                }
                LayoutItem::Measured(m) => {
                    // `scene_starts` is `ldh measure`'s, not a trace field.
                    for (name, a) in m.iter().filter(|(n, _)| *n != SCENE_STARTS) {
                        measured.push((drain::counter(name)?, symbols.resolve(a)?));
                    }
                }
                LayoutItem::Sound(w) => {
                    sound = Some((symbols.resolve(&w.from)?, symbols.resolve(&w.to)?));
                }
                LayoutItem::Canvases(m) => {
                    for (name, c) in m.iter() {
                        canvases.push(CanvasRead {
                            name: name.to_owned(),
                            buffer: symbols.resolve(&c.buffer)?,
                            bytes: c.bytes,
                            dirty: symbols.resolve(&c.dirty)?,
                            tiles: c.tiles,
                        });
                    }
                }
                LayoutItem::Scoped(m) => {
                    for (p, scenes) in m.iter() {
                        if scenes.names().is_empty() {
                            return Err(layout(format!("`$scoped` scopes `{p}` to no scene")));
                        }
                        scoped.extend(scenes.names().iter().map(|s| (p.to_owned(), s.clone())));
                    }
                }
            }
        }
        let canvas_paths: Vec<String> = canvases.iter().flat_map(CanvasRead::paths).collect();
        for (path, scene) in &scoped {
            drain::check_scoped(path, scene, &fields, &pools, &canvas_paths)?;
        }
        let ticks = match fields.iter().find(|f| f.path == "ticks") {
            None => {
                return Err(layout(
                    "no `ticks` field: the boundary protocol needs the tick counter",
                ));
            }
            Some(f) => match &f.ty {
                FieldType::Scalar(s) if s.name() == "u16" => TickCounter::U16(f.at),
                FieldType::Scalar(s) if s.name() == "u32" => TickCounter::U32(f.at),
                other => {
                    return Err(layout(format!(
                        "`ticks` is {other}; the tick counter is u16 or u32"
                    )));
                }
            },
        };
        for (name, owners) in &pools {
            if let Some(o) = owners.iter().find(|o| !live.iter().any(|(l, _)| l == *o)) {
                return Err(layout(format!(
                    "pool `{name}` counts `{o}`, which `$live` does not test"
                )));
            }
        }
        Ok(Plan {
            ticks,
            ready,
            live,
            pools,
            trails,
            excluded,
            display,
            measured,
            sound,
            scoped,
            symbols: symbols.clone(),
            bank: symbols.address(super::symbols::CUR_BANK),
            blocks: blocks(&fields),
            fields,
            canvases,
        })
    }

    /// The condition that holds once the tick counter reads `n`. gbcli's
    /// expressions have no `u32[ ]`, so a u32 counter is two u16 halves.
    fn ticks_read(&self, n: u64) -> Result<String, HarnessError> {
        match self.ticks {
            TickCounter::U16(a) if n <= 0xFFFF => Ok(format!("u16[${a:04X}] == {n}")),
            TickCounter::U16(_) => Err(layout(format!(
                "a u16 tick counter cannot count to {n}; run fewer ticks or widen it to u32"
            ))),
            TickCounter::U32(a) if n <= 0xFFFF_FFFF => Ok(format!(
                "u16[${a:04X}] == {} && u16[${:04X}] == {}",
                n & 0xFFFF,
                a + 2,
                n >> 16
            )),
            TickCounter::U32(_) => Err(layout(format!("a u32 tick counter cannot count to {n}"))),
        }
    }

    /// The first request's run: to `$ready` (default: the tick counter
    /// reading 0), at most 600 frames.
    pub fn ready(&self) -> RunArgs {
        let until = match &self.ready {
            Some(r) => r.clone(),
            None => self.ticks_read(0).expect("every counter reads 0"),
        };
        RunArgs {
            until: Some(until),
            frames: Some(READY_FRAMES),
            ..RunArgs::default()
        }
    }

    /// Whether any field is a union's payload, so a poke's address can
    /// depend on a tag (and a driver must hand [`Plan::boundary`] the
    /// record the machine holds).
    pub fn tracks_variants(&self) -> bool {
        self.fields.iter().any(|f| f.when.is_some())
    }

    /// The field a poke writes. Where several fields share its path (a
    /// union's payload field the variants all name, each at its own
    /// address and width), the one whose variant the record holds: the
    /// interpreter pokes the held variant's field.
    fn place(&self, p: &Poke, tags: &mut Tags<'_>) -> Result<&FieldRead, HarnessError> {
        let mut named = self.fields.iter().filter(|f| f.path == p.path);
        let Some(first) = named.next() else {
            return Err(layout(format!(
                "the script pokes `{}`, which the layout does not name",
                p.path
            )));
        };
        let Some(second) = named.next() else {
            return Ok(first);
        };
        [first, second]
            .into_iter()
            .chain(named)
            .find(|f| {
                f.when.as_ref().is_none_or(|w| {
                    w.chain()
                        .all(|(field, is)| tags.get(field) == Some(RawValue::from(is)))
                })
            })
            .ok_or_else(|| {
                layout(format!(
                    "the script pokes `{}`, which the variant the record holds does not have",
                    p.path
                ))
            })
    }

    /// Tick `tick`'s request: its key changes and pokes at the stop before
    /// it, then a run until the tick counter reads `tick + 1`, at most 10
    /// frames, reading every byte the layout names (a block of adjacent fields by `view memory` after the run, ▸ blocks).
    pub fn boundary(
        &self,
        tick: u32,
        keys: Vec<KeyEvent>,
        pokes: &[Poke],
    ) -> Result<RunArgs, HarnessError> {
        self.boundary_at(tick, keys, pokes, None)
    }

    /// [`Plan::boundary`] placing each poke by the union variants `at`, the
    /// record the machine holds before the pokes, says it holds. With
    /// `None` a payload field several variants name cannot be placed and
    /// is refused.
    pub fn boundary_at(
        &self,
        tick: u32,
        keys: Vec<KeyEvent>,
        pokes: &[Poke],
        at: Option<&TraceRecord>,
    ) -> Result<RunArgs, HarnessError> {
        let mut tags = Tags::new(at);
        let writes = pokes
            .iter()
            .map(|p| {
                let f = self.place(p, &mut tags)?;
                let bytes = match &f.ty {
                    FieldType::Scalar(s) if f.path.starts_with("camera.") => {
                        s.to_le_bytes(drain::camera_poke(&f.path, *s, p.raw)?)
                    }
                    FieldType::Scalar(s) => s.to_le_bytes(p.raw),
                    FieldType::Enum(_) => vec![p.raw as u8],
                };
                if f.tag {
                    tags.set(&f.path, p.raw);
                }
                Ok(WriteArg {
                    kind: WriteKind::Poke,
                    target: format!("${:04X}", f.at),
                    bytes,
                })
            })
            .collect::<Result<Vec<_>, HarnessError>>()?;
        Ok(RunArgs {
            until: Some(self.ticks_read(u64::from(tick) + 1)?),
            frames: Some(BOUNDARY_FRAMES),
            read: self.reads(),
            keys,
            writes,
            audio: self.sound.map(|_| {
                Box::new(AudioArgs {
                    log: true,
                    ..AudioArgs::default()
                })
            }),
            ..RunArgs::default()
        })
    }

    /// Every byte a boundary reads as gbcli expressions, in decode order:
    /// all but the blocks' ([`Plan::splice`] puts those back).
    pub(super) fn reads(&self) -> Vec<String> {
        let byte = |a: u16| format!("[${a:04X}]");
        let mut out = Vec::with_capacity(self.expr_count());
        let mut blocks = self.blocks.iter().peekable();
        let mut i = 0;
        while i < self.fields.len() {
            if let Some(b) = blocks.next_if(|b| b.first == i) {
                i += b.count;
                continue;
            }
            let f = &self.fields[i];
            out.extend((0..width(&f.ty) as u16).map(|k| byte(f.at + k)));
            i += 1;
        }
        out.extend(self.live.iter().map(|(_, a)| byte(*a)));
        for t in &self.trails {
            out.extend([byte(t.at), byte(t.at + 1)]);
        }
        for d in &self.display {
            out.extend((0..d.width() as u16).map(|i| byte(d.at + i)));
        }
        for (_, a) in &self.measured {
            out.extend([byte(*a), byte(a + 1)]);
        }
        out.extend(self.bank.map(byte));
        out
    }

    /// Whether a record's `display` is read at the next boundary, after
    /// the drain that applies its tick's frame, or its `sound` logged
    /// there, by the sound step in the VBlank after the tick publishes; so
    /// a run reads one boundary more than it has records (06 ▸ Trace
    /// format).
    pub fn reads_after_drain(&self) -> bool {
        !self.display.is_empty() || self.sound.is_some()
    }

    /// The sound step's writes among a boundary's audio log, in order.
    pub fn sound_writes(&self, log: &[ApuWriteLine]) -> Option<Vec<(u16, u8)>> {
        let (from, to) = self.sound?;
        Some(
            log.iter()
                .filter(|w| (from..to).contains(&w.pc))
                .map(|w| (w.addr, w.value))
                .collect(),
        )
    }

    /// How many values a boundary's reads answer, the blocks' bytes among
    /// them (what [`Plan::decode`] takes).
    pub fn read_count(&self) -> usize {
        self.fields.iter().map(|f| width(&f.ty)).sum::<usize>()
            + self.live.len()
            + 2 * self.trails.len()
            + self
                .display
                .iter()
                .map(DisplayFieldRead::width)
                .sum::<usize>()
            + 2 * self.measured.len()
            + usize::from(self.bank.is_some())
    }

    /// Whether the layout maps `path` to memory.
    pub(super) fn maps(&self, path: &str) -> bool {
        self.fields.iter().any(|f| f.path == path)
    }

    /// What the layout lets a comparison see. A pool counted from `$live`
    /// is compared as `pools.<n>`; one also mapped to memory is compared
    /// both ways, its byte as `pools.<n>` and its count as
    /// `pools.<n>.$live` (as S2's retired oracle.py compares both).
    pub fn scope(&self) -> Scope {
        let mut fields: BTreeSet<String> = self.fields.iter().map(|f| f.path.clone()).collect();
        fields.extend(self.pools.iter().map(|(n, _)| format!("pools.{n}")));
        fields.extend(self.display.iter().map(|d| d.path.clone()));
        fields.extend(self.canvases.iter().flat_map(CanvasRead::paths));
        if self.sound.is_some() {
            fields.insert("sound".into());
        }
        Scope {
            fields,
            live: self.live.iter().map(|(o, _)| o.clone()).collect(),
            counted: self
                .pools
                .iter()
                .filter(|(n, _)| self.maps(&format!("pools.{n}")))
                .map(|(n, owners)| (n.clone(), owners.clone()))
                .collect(),
            scoped: self.scoped.clone(),
            empty: self
                .display
                .iter()
                .filter(|d| d.how == DisplayRead::Empty)
                .map(|d| d.path.clone())
                .collect(),
        }
    }

    /// The paths the layout excludes, with why: printed, never compared.
    pub fn excluded(&self) -> &[(String, String)] {
        &self.excluded
    }
}

/// The union tags a boundary's pokes are placed by: the record the
/// machine holds, with the pokes written so far over it.
struct Tags<'r> {
    base: Option<&'r TraceRecord>,
    flat: Option<BTreeMap<String, FieldValue>>,
    written: BTreeMap<String, RawValue>,
}

impl<'r> Tags<'r> {
    fn new(base: Option<&'r TraceRecord>) -> Self {
        Tags {
            base,
            flat: None,
            written: BTreeMap::new(),
        }
    }

    fn set(&mut self, path: &str, raw: RawValue) {
        self.written.insert(path.to_owned(), raw);
    }

    /// The tag at `path`. The record is flattened at the first poke that
    /// needs it, not before: a record of thousands of leaves is costly
    /// to flatten (question 925).
    fn get(&mut self, path: &str) -> Option<RawValue> {
        if let Some(v) = self.written.get(path) {
            return Some(*v);
        }
        let base = self.base?;
        match self.flat.get_or_insert_with(|| flatten(base)).get(path) {
            Some(FieldValue::Int(v)) => Some(*v),
            _ => None,
        }
    }
}
