//! The layout map (06 ▸ The target seam; `project/design/trace.md` ▸ Layout
//! file): each traced path at an absolute address with its type, the tick
//! counter, the scene byte, the scene-start counter (`$measured`), each
//! slot's kind byte, each pool's slots, each owner's trail records, and
//! the paths that only some scenes' arms hold, scoped to those scenes. The
//! oracle reads state through it, so nothing above the backend parses an assembler's symbols; `$ready` names the one word the
//! hardware layer sets, by symbol, as gbcli expressions take it.

use ldh_ir::lir::{self, Shape};
use ldh_ir::{
    Address, CanvasSpec, DisplayField, DisplayRead, FieldSpec, FieldType, FieldWhen, Layout,
    LayoutItem, OrderedMap, SCENE_STARTS, ScopedScenes, SoundWriter, TrailAddresses,
};
use ldh_tables::Scalar;

fn abs(a: u16) -> Address {
    Address::absolute(a)
}

fn field(path: String, address: u16, ty: FieldType) -> LayoutItem {
    LayoutItem::Field {
        path,
        spec: FieldSpec {
            address: abs(address),
            ty,
            when: None,
        },
    }
}

/// An owner's field at `address`, its path `prefix` and its name; a union
/// payload field's variant names its tag under the same prefix (06 ▸
/// Trace format ▸ Unions).
fn owned(prefix: &str, f: &lir::Field, address: u16) -> LayoutItem {
    LayoutItem::Field {
        path: format!("{prefix}{}", f.name),
        spec: FieldSpec {
            address: abs(address),
            ty: FieldType::Scalar(f.ty),
            when: f.when.as_ref().map(|w| prefixed(prefix, w)),
        },
    }
}

fn prefixed(prefix: &str, w: &FieldWhen) -> FieldWhen {
    FieldWhen {
        field: format!("{prefix}{}", w.field),
        is: w.is,
        above: w.above.iter().map(|a| prefixed(prefix, a)).collect(),
    }
}

fn word(p: &lir::Program, name: &str) -> u16 {
    p.memory.symbol(name).map_or(0, |s| s.address)
}

/// A record's resume address: the record itself, or past a T's timer.
fn resume(t: &lir::Trail) -> Option<u16> {
    t.record
        .map(|r| if t.shape == Shape::T { r + 2 } else { r })
}

/// The trace path of each slot of a group: `actors.Kind[i]`.
fn slot_paths(p: &lir::Program, g: &lir::SlotGroup) -> Vec<String> {
    let name = &p.kinds[g.kind].name;
    (0..g.slots.len())
        .map(|i| format!("actors.{name}[{}]", g.first_index + i))
        .collect()
}

pub fn layout_map(p: &lir::Program) -> Layout {
    let mut items = vec![
        LayoutItem::Ready("[wReady] == 1".to_owned()),
        field(
            "ticks".into(),
            word(p, "wTicks"),
            FieldType::Scalar(Scalar::U32),
        ),
    ];
    let scenes: Vec<String> = p.scenes.iter().map(|s| s.name.clone()).collect();
    items.push(field(
        "scene".into(),
        word(p, "wScene"),
        FieldType::Enum(scenes),
    ));
    // The default rand stream (patterns.md K12), the one the backend keeps.
    items.push(field(
        "rng.default".into(),
        word(p, "wRng"),
        FieldType::Scalar(Scalar::U16),
    ));
    // Each named stream's state (rand_streams.rs).
    for v in p.vars.iter().filter(|v| v.name.starts_with("rng.")) {
        items.push(field(
            v.name.clone(),
            v.offset,
            FieldType::Scalar(Scalar::U16),
        ));
    }
    for v in p.vars.iter().filter(|v| v.traced) {
        items.push(owned("vars.", v, v.offset));
    }
    // Each parted sprite's look, a byte a part for its variant (06 ▸ Trace
    // format ▸ Streaming in the trace); the look outlives scenes, so it is
    // compared in every one.
    for look in &p.looks {
        for (i, part) in (0u16..).zip(&look.parts) {
            items.push(field(
                format!("stream.sprites.{}.variants.{}", look.sprite, part.name),
                look.word + i,
                FieldType::Enum(part.variants.clone()),
            ));
        }
    }
    // The music as the driver holds it (ldh-gb music.rs), which the
    // run keeps across scenes: the song by name, "none" for none.
    if !p.songs.is_empty() {
        let songs = std::iter::once("none".to_owned())
            .chain(p.songs.iter().map(|s| s.name.clone()))
            .collect();
        items.push(field(
            "music.song".into(),
            word(p, "wMusSong"),
            FieldType::Enum(songs),
        ));
        let states = ldh_ir::MusicState::ALL
            .iter()
            .map(|s| s.name().to_owned())
            .collect();
        items.push(field(
            "music.state".into(),
            word(p, "wMusState"),
            FieldType::Enum(states),
        ));
    }
    let mut scoped = OrderedMap::default();
    let mut excluded = OrderedMap::default();
    let multi = p.scenes.len() > 1;
    for s in &p.scenes {
        for f in s.fields.iter().filter(|f| f.traced) {
            let path = format!("scene_fields.{}", f.name);
            let elsewhere = p
                .scenes
                .iter()
                .any(|o| o.name != s.name && o.fields.iter().any(|g| g.name == f.name));
            if elsewhere {
                excluded.push(path, "a field of two scenes at two addresses".to_owned());
                continue;
            }
            items.push(owned("scene_fields.", f, s.record + f.offset));
            if multi {
                scoped.push(path, ScopedScenes::One(s.name.clone()));
            }
        }
    }
    // Each cell of a `ram` map's shadow, read while its scene shows it
    // (06 ▸ Trace format's `maps`).
    for (h, m) in p.maps.iter().enumerate() {
        let Some(shadow) = m.shadow else { continue };
        for r in 0..u16::from(m.height) {
            for c in 0..u16::from(m.width) {
                let path = format!("maps.{}.r{r}c{c}", m.name);
                let at = shadow + r * u16::from(m.width) + c;
                items.push(field(path, at, FieldType::Scalar(Scalar::U8)));
            }
        }
        // Out of the scenes naming it, the shadow is another scene's
        // memory, or holds what the last showing scene left where the
        // interpreter reads the map's data. A choosing scene loads it, but
        // the interpreter's record lists only the map it chose, so it is
        // not compared there.
        let names: Vec<String> = (p.scenes.iter())
            .filter(|s| {
                s.map.as_ref().is_some_and(|m| {
                    m.pick.is_none() && m.options.iter().any(|o| usize::from(o.map) == h)
                })
            })
            .map(|s| s.name.clone())
            .collect();
        let scenes = match names.as_slice() {
            [] => continue,
            [one] => ScopedScenes::One(one.clone()),
            _ => ScopedScenes::Many(names),
        };
        scoped.push(format!("maps.{}.", m.name), scenes);
    }
    let mut live = OrderedMap::default();
    let mut pools = OrderedMap::default();
    let mut at = OrderedMap::default();
    for s in &p.scenes {
        if let Some(main) = s.trails.iter().find(|t| t.trigger == lir::Trigger::Main)
            && let Some(r) = resume(main)
        {
            let mut m = OrderedMap::default();
            m.push(s.name.clone(), abs(r));
            at.push(s.name.clone(), TrailAddresses::Named(m));
        }
    }
    for g in &p.groups {
        let kind = &p.kinds[g.kind];
        let paths = slot_paths(p, g);
        // Out of the scenes that hold it, a group's bytes are another
        // scene's (or what the last scene left there): its actors and its
        // count are compared only in its own scenes.
        let held_by = (multi && g.scenes.len() < p.scenes.len()).then(|| {
            let names: Vec<String> = g.scenes.iter().map(|&s| p.scenes[s].name.clone()).collect();
            match names.as_slice() {
                [one] => ScopedScenes::One(one.clone()),
                _ => ScopedScenes::Many(names),
            }
        });
        for (path, &base) in paths.iter().zip(&g.slots) {
            live.push(path.clone(), abs(base));
            items.push(field(
                format!("{path}.gen"),
                base + 1,
                FieldType::Scalar(Scalar::U8),
            ));
            for f in kind.fields.iter().filter(|f| f.traced) {
                items.push(owned(&format!("{path}."), f, base + f.offset));
            }
            let records: Vec<Address> = kind
                .trails
                .iter()
                .filter_map(resume)
                .map(|r| abs(base + r))
                .collect();
            if !records.is_empty() {
                let key = path.trim_start_matches("actors.").to_owned();
                at.push(key, TrailAddresses::List(records));
            }
            if let Some(scenes) = &held_by {
                scoped.push(format!("{path}."), scenes.clone());
            }
        }
        if let Some(pool) = &g.pool {
            if let Some(scenes) = held_by {
                scoped.push(format!("pools.{pool}"), scenes);
            }
            pools.push(pool.clone(), paths);
        }
    }
    if !live.is_empty() {
        items.push(LayoutItem::Live(live));
    }
    if !pools.is_empty() {
        items.push(LayoutItem::Pools(pools));
    }
    if !at.is_empty() {
        items.push(LayoutItem::At(at));
    }
    match p.memory.symbol(crate::camera::CAMERA) {
        Some(c) => {
            for (i, axis) in ["x", "y"].iter().enumerate() {
                items.push(field(
                    format!("camera.{axis}"),
                    c.address + 3 * i as u16,
                    FieldType::Scalar(Scalar::Px),
                ));
            }
        }
        None => {
            excluded.push(
                "camera.*".to_owned(),
                "the program never names `camera`, which stays at (0, 0)".to_owned(),
            );
        }
    }
    // Each canvas's buffer and dirty bits (06 ▸ Trace format ▸ Canvases in
    // the trace); a scene's own canvas is its arm's, compared only there.
    if !p.canvases.is_empty() {
        let mut canvases = OrderedMap::default();
        for c in &p.canvases {
            canvases.push(
                c.name.clone(),
                CanvasSpec {
                    buffer: abs(c.buffer),
                    bytes: c.bytes(),
                    dirty: abs(c.dirty),
                    tiles: c.tiles(),
                },
            );
            if let Some(s) = c.scene.filter(|_| multi) {
                scoped.push(
                    format!("canvases.{}.", c.name),
                    ScopedScenes::One(p.scenes[s].name.clone()),
                );
            }
        }
        items.push(LayoutItem::Canvases(canvases));
    }
    items.push(LayoutItem::Excluded(excluded));
    if !scoped.is_empty() {
        items.push(LayoutItem::Scoped(scoped));
    }
    let mut measured = OrderedMap::default();
    measured.push(SCENE_STARTS.to_owned(), abs(word(p, "wSceneStarts")));
    if p.queue.is_some() {
        items.push(display());
        measured.push(
            "tear_unallowed".to_owned(),
            Address::symbol("hTearUnallowed", 0),
        );
    }
    items.push(LayoutItem::Measured(measured));
    // The sound step's code, by the labels ldh-gb gives its bounds (06 ▸
    // Trace format ▸ Sound in the trace).
    if p.sound.is_some() {
        items.push(LayoutItem::Sound(SoundWriter {
            from: Address::symbol("SoundStep", 0),
            to: Address::symbol("SoundStepEnd", 0),
        }));
    }
    Layout { items }
}

/// `$display` of a program with a write queue (06 ▸ Trace format): the
/// visible lane's backlog in charged bytes, the drain stops that tore and
/// the drain requests of blocked appends served (question 813), in the
/// hardware layer's words (ldh-gb queue.asm), as each tick's start
/// keeps them: the harness reads them at the next tick's boundary, past
/// any drain that tick's blocked appends ask for. Its `$measured` counts
/// the tears in groups not opted in (`hTearUnallowed`).
fn display() -> LayoutItem {
    let mut display = OrderedMap::default();
    // The queue's WRAM words (lir::Kernel::Queue), in their order.
    let words = lir::Kernel::Queue.words().iter().map(|(w, _)| *w);
    for (name, symbol) in ["backlog.visible", "tear", "blocked"]
        .into_iter()
        .zip(words)
    {
        display.push(
            name.to_owned(),
            DisplayField {
                address: Address::symbol(symbol, 0),
                ty: FieldType::Scalar(Scalar::U16),
                how: DisplayRead::Exact,
            },
        );
    }
    LayoutItem::Display(display)
}

/// Whether a layout path is state of scene `scene`'s arm, or of no arm
/// (a `var`, the tick counter): the paths that can be read in that scene.
pub fn path_in_scene(p: &lir::Program, path: &str, scene: usize) -> bool {
    if let Some(name) = path.strip_prefix("scene_fields.") {
        return p.scenes[scene].fields.iter().any(|f| f.name == name);
    }
    if let Some(rest) = path.strip_prefix("maps.") {
        return p.maps.iter().enumerate().any(|(h, m)| {
            rest.strip_prefix(m.name.as_str())
                .is_some_and(|r| r.starts_with('.'))
                && shown_in(p, h).any(|s| s == scene)
        });
    }
    if path.starts_with("actors.") {
        return p.groups.iter().any(|g| {
            g.scenes.contains(&scene)
                && slot_paths(p, g).iter().any(|s| {
                    path.strip_prefix(s.as_str())
                        .is_some_and(|r| r.starts_with('.'))
                })
        });
    }
    true
}

/// The scenes naming or choosing map `h`, whose starts load its shadow.
fn shown_in(p: &lir::Program, h: usize) -> impl Iterator<Item = usize> + '_ {
    p.scenes.iter().enumerate().filter_map(move |(si, s)| {
        let m = s.map.as_ref()?;
        m.options
            .iter()
            .any(|o| usize::from(o.map) == h)
            .then_some(si)
    })
}
