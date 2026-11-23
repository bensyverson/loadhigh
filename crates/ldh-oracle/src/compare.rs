//! Comparison: two traces of one program, record by record, over ldh-ir's
//! trace types alone, so it knows no target (07 ▸ Rust workspace, the
//! target seam). The other side is whatever a harness made from a target:
//! a trace whose records carry only the fields its layout names.
//!
//! Record k is the state after tick k − 1, and a divergence is named by
//! that number, the record's `tick` (`project/design/trace.md` ▸ Tick
//! numbering). `at`, `wrote`, `measured` and `budget` are never compared
//! (06 ▸ Trace format); `at` is reported beside a divergence.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use ldh_ir::{RawValue, TraceRecord};

/// One compared field's value: a raw integer, or a name (the scene).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FieldValue {
    Int(RawValue),
    Name(String),
}

impl fmt::Display for FieldValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FieldValue::Int(v) => write!(f, "{v}"),
            FieldValue::Name(n) => f.write_str(n),
        }
    }
}

/// A record's compared part as `{path: value}`, the paths a layout names:
/// `ticks`, `scene`, `vars.<n>`, `scene_fields.<n>`,
/// `actors.<Kind>[<slot>].gen` and `.<field>`, `pools.<n>`, `camera.x|y`,
/// `rng.<stream>`, `maps.<map>.<cell>`, `bands.<target>.<line>`,
/// `display.…`, `canvases.<n>.sum` and `.dirty`, `music.song` and
/// `music.state`, and `sound`, a tick's
/// sound writes as one value. A union field is its `vars` (or other) entries as the
/// record holds them: `<name>` its variant, `<name>.<field>` the current
/// variant's payload; an array's element likewise, `<name>[i]` and below
/// (`vars.tracks[0].note`).
pub fn flatten(rec: &TraceRecord) -> BTreeMap<String, FieldValue> {
    let mut out = BTreeMap::new();
    let mut int = |path: String, v: RawValue| {
        out.insert(path, FieldValue::Int(v));
    };
    int("ticks".into(), rec.tick.into());
    for (k, v) in &rec.vars {
        int(format!("vars.{k}"), *v);
    }
    for (k, v) in &rec.scene_fields {
        int(format!("scene_fields.{k}"), *v);
    }
    for a in &rec.actors {
        let base = format!("actors.{}[{}]", a.kind, a.slot);
        int(format!("{base}.gen"), a.generation.into());
        for (k, v) in &a.fields {
            int(format!("{base}.{k}"), *v);
        }
    }
    for (k, v) in &rec.pools {
        int(format!("pools.{k}"), (*v).into());
    }
    int("camera.x".into(), rec.camera.x);
    int("camera.y".into(), rec.camera.y);
    for (k, v) in &rec.rng {
        int(format!("rng.{k}"), (*v).into());
    }
    for (m, cells) in rec.maps.iter().flatten() {
        for (k, v) in cells {
            int(format!("maps.{m}.{k}"), *v);
        }
    }
    for (target, lines) in rec.bands.iter().flatten() {
        for b in lines {
            int(format!("bands.{target}.{}", b.line), b.value);
        }
    }
    if let Some(d) = &rec.display {
        int("display.backlog.double".into(), d.backlog.double.into());
        int("display.backlog.visible".into(), d.backlog.visible.into());
        int("display.blocked".into(), d.blocked.into());
        int("display.pending".into(), d.pending.into());
        int("display.shown".into(), d.shown.into());
        int("display.tear".into(), d.tear.into());
    }
    // Each canvas's checksum and dirty tiles (06 ▸ Trace format ▸
    // Canvases in the trace).
    for (name, c) in rec.canvases.iter().flatten() {
        int(format!("canvases.{name}.dirty"), c.dirty.into());
        int(format!("canvases.{name}.sum"), c.sum.into());
    }
    // The sound step's writes for the tick, in order, as one value: a
    // tick that wrote nothing has none (06 ▸ Trace format ▸ Sound in the
    // trace).
    if let Some(writes) = rec.sound.as_ref().filter(|w| !w.is_empty()) {
        let text: Vec<String> = writes
            .iter()
            .map(|(a, v)| format!("${a:04X}=${v:02X}"))
            .collect();
        out.insert("sound".into(), FieldValue::Name(text.join(" ")));
    }
    // Each parted sprite's look, a part's variant by name (06 ▸ Trace
    // format ▸ Streaming in the trace). The rest of `stream` no ROM layout
    // places yet, so it is not flattened.
    for (sprite, look) in rec.stream.iter().flat_map(|s| &s.sprites) {
        for (part, variant) in &look.variants {
            out.insert(
                format!("stream.sprites.{sprite}.variants.{part}"),
                FieldValue::Name(variant.clone()),
            );
        }
    }
    // The music, the song by name ("none" for none) and its state (04
    // §7a ▸ Music), in a program that declares a song.
    if let Some(m) = &rec.music {
        let song = m.song.clone().unwrap_or_else(|| "none".to_owned());
        out.insert("music.song".into(), FieldValue::Name(song));
        out.insert(
            "music.state".into(),
            FieldValue::Name(m.state.name().into()),
        );
    }
    out.insert("scene".into(), FieldValue::Name(rec.scene.clone()));
    out
}

/// Whether `entry` of [`Scope::scoped`] (a path, or a prefix ending in
/// `.`) scopes `path`.
pub fn scoped_by(path: &str, entry: &str) -> bool {
    path == entry || (entry.ends_with('.') && path.starts_with(entry))
}

/// The actor a path belongs to, `actors.Kind[slot]`, if it is an actor's.
pub fn owner_of(path: &str) -> Option<&str> {
    let rest = path.strip_prefix("actors.")?;
    let close = rest.find("].")?;
    Some(&path[.."actors.".len() + close + 1])
}

/// What the other side can see, and so what is compared.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Scope {
    /// The compared paths.
    pub fields: BTreeSet<String>,
    /// The actors (`actors.Kind[slot]`) whose liveness the other side
    /// reports. Each one's liveness is compared every record, as the path
    /// `actors.Kind[slot].live`, and its fields only while it is live on
    /// both sides. An actor not listed is taken as live on the other side
    /// whenever the layout names its fields.
    pub live: BTreeSet<String>,
    /// Pools the other side both reads (`pools.<n>`, a compared field)
    /// and counts from its actors' liveness, each with the actors it
    /// counts: the interpreter's `pools.<n>` is compared with that count
    /// too, as the path `pools.<n>.$live`.
    pub counted: BTreeMap<String, Vec<String>>,
    /// Paths, or prefixes ending in `.`, each compared only while both
    /// records are in its scene: a scene's fields and its map's cells,
    /// which no other scene has (`project/design/trace.md` ▸ `$scoped`), and a
    /// slot group's actors and count, which only the scenes that hold it
    /// have. A path several entries scope is compared while both records
    /// are in any one of their scenes.
    pub scoped: Vec<(String, String)>,
    /// Compared paths the other side reports only as empty or not (the S3
    /// layer counts records left where the design charges bytes): each is
    /// compared as `<path>.empty`, 1 for empty.
    pub empty: BTreeSet<String>,
}

/// One field that differs at one record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Divergence {
    /// The record's number, k for the state after tick k − 1.
    pub tick: u32,
    pub path: String,
    /// None where the side has no such field (an actor not live there).
    pub interpreter: Option<FieldValue>,
    pub other: Option<FieldValue>,
    /// Each side's `at` at that record (06 ▸ Trace format), not compared.
    pub interpreter_at: BTreeMap<String, BTreeMap<String, String>>,
    pub other_at: BTreeMap<String, BTreeMap<String, String>>,
}

/// One diverging path: its first divergence and how many records differ.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PathDivergence {
    pub first: Divergence,
    pub records: usize,
}

/// The verdict of [`compare`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Comparison {
    /// What the other side is called in the report (`rom`).
    pub other_name: String,
    /// Records on each side; only the shorter run's are compared.
    pub interpreter_records: usize,
    pub other_records: usize,
    /// Compared fields (pool counts beside a read counter included) and
    /// liveness tests per record.
    pub fields: usize,
    pub live: usize,
    /// Every field-record that differs.
    pub divergences: usize,
    /// Each diverging path, in the order of its first divergence.
    pub paths: Vec<PathDivergence>,
    /// Paths the interpreter traces that the other side cannot see: never
    /// compared, so listed, so that a sparse layout cannot pass silently.
    pub not_compared: Vec<String>,
    /// The first record at which the other side's `measured` counts an
    /// unallowed tear: never compared, but it fails the run (06 ▸ Trace
    /// format; 04 §7).
    pub tear_unallowed: Option<u32>,
    /// The other side's lag frames over the compared records, reported.
    pub lag: Option<u32>,
}

impl Comparison {
    /// The first divergence, the one that names the bug.
    pub fn first(&self) -> Option<&Divergence> {
        self.paths.first().map(|p| &p.first)
    }

    /// True when every compared field agrees at every record, both runs
    /// have as many records, and the other side counts no unallowed tear.
    pub fn agrees(&self) -> bool {
        self.divergences == 0
            && self.interpreter_records == self.other_records
            && self.tear_unallowed.is_none()
    }
}

/// Compares `interpreter`'s records with `other`'s, record k with record
/// k, over `scope`.
pub fn compare(
    interpreter: &[TraceRecord],
    other: &[TraceRecord],
    scope: &Scope,
    other_name: &str,
) -> Comparison {
    let mut paths: Vec<PathDivergence> = Vec::new();
    let mut index: BTreeMap<String, usize> = BTreeMap::new();
    let mut divergences = 0;
    let mut traced = BTreeSet::new();
    let mut tear_unallowed = None;
    let mut lag = None;
    for (ours, theirs) in interpreter.iter().zip(other) {
        let a = flatten(ours);
        let b = flatten(theirs);
        // Only the paths left out are kept: cloning every compared path
        // each record cost a run of the music app's thousands of leaves
        // (an array's elements, question 925) more than comparing them.
        for k in a.keys() {
            if !scope.fields.contains(k) && !traced.contains(k) {
                traced.insert(k.clone());
            }
        }
        let tick = ours.tick;
        let mut diverge = |path: String, x: Option<FieldValue>, y: Option<FieldValue>| {
            divergences += 1;
            match index.get(&path) {
                Some(&i) => paths[i].records += 1,
                None => {
                    index.insert(path.clone(), paths.len());
                    paths.push(PathDivergence {
                        first: Divergence {
                            tick,
                            path,
                            interpreter: x,
                            other: y,
                            interpreter_at: ours.at.clone(),
                            other_at: theirs.at.clone(),
                        },
                        records: 1,
                    });
                }
            }
        };
        let live_in = |m: &BTreeMap<String, FieldValue>, owner: &str| {
            m.range(format!("{owner}.")..)
                .next()
                .is_some_and(|(k, _)| owner_of(k) == Some(owner))
        };
        let in_scene = |m: &BTreeMap<String, FieldValue>, scene: &str| {
            m.get("scene") == Some(&FieldValue::Name(scene.to_owned()))
        };
        // Whether `path` is compared at this record: no entry scopes it,
        // or both records are in a scene one of its entries names.
        let in_scope = |path: &str| {
            let mut scenes = scope
                .scoped
                .iter()
                .filter(|(p, _)| scoped_by(path, p))
                .peekable();
            scenes.peek().is_none() || scenes.any(|(_, s)| in_scene(&a, s) && in_scene(&b, s))
        };
        for owner in &scope.live {
            // A slot in some scenes' arms of the union is theirs: out of
            // them, its kind byte is another scene's data.
            let live_path = format!("{owner}.live");
            if !in_scope(&live_path) {
                continue;
            }
            let (x, y) = (live_in(&a, owner), live_in(&b, owner));
            if x != y {
                let bit = |l: bool| Some(FieldValue::Int(l.into()));
                diverge(live_path, bit(x), bit(y));
            }
        }
        for path in &scope.fields {
            if let Some(owner) = owner_of(path)
                && scope.live.contains(owner)
                && !(live_in(&a, owner) && live_in(&b, owner))
            {
                continue;
            }
            if !in_scope(path) {
                continue;
            }
            let (x, y) = (a.get(path), b.get(path));
            if scope.empty.contains(path) {
                let empty = |v: Option<&FieldValue>| {
                    v.map(|v| FieldValue::Int((v == &FieldValue::Int(0)).into()))
                };
                let (x, y) = (empty(x), empty(y));
                if x != y {
                    diverge(format!("{path}.empty"), x, y);
                }
            } else if x != y {
                diverge(path.clone(), x.cloned(), y.cloned());
            }
        }
        if tear_unallowed.is_none() && theirs.measured.is_some_and(|m| m.tear_unallowed > 0) {
            tear_unallowed = Some(tick);
        }
        if let Some(m) = theirs.measured {
            lag = Some(m.lag);
        }
        for (name, owners) in &scope.counted {
            if !in_scope(&format!("pools.{name}")) {
                continue;
            }
            let n = owners.iter().filter(|o| live_in(&b, o)).count();
            let x = a.get(&format!("pools.{name}"));
            let y = FieldValue::Int(n as RawValue);
            if x != Some(&y) {
                diverge(format!("pools.{name}.$live"), x.cloned(), Some(y));
            }
        }
    }
    // Stable: paths that first diverge at one record keep the order they
    // were met in, liveness first, then the fields by path.
    paths.sort_by_key(|p| p.first.tick);
    let not_compared = traced
        .into_iter()
        .filter(|p| {
            !scope.fields.contains(p) && !owner_of(p).is_some_and(|o| p == &format!("{o}.live"))
        })
        .collect();
    Comparison {
        other_name: other_name.into(),
        interpreter_records: interpreter.len(),
        other_records: other.len(),
        fields: scope.fields.len() + scope.counted.len(),
        live: scope.live.len(),
        divergences,
        paths,
        not_compared,
        tear_unallowed,
        lag,
    }
}

fn value(v: &Option<FieldValue>) -> String {
    v.as_ref()
        .map_or_else(|| "absent".into(), ToString::to_string)
}

/// `at` as `Owner.trail statement` pairs, or `none`.
fn at(at: &BTreeMap<String, BTreeMap<String, String>>) -> String {
    let pairs: Vec<String> = at
        .iter()
        .flat_map(|(owner, trails)| trails.iter().map(move |(t, s)| format!("{owner}.{t} {s}")))
        .collect();
    if pairs.is_empty() {
        "none".into()
    } else {
        pairs.join(", ")
    }
}

impl fmt::Display for Comparison {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let other = &self.other_name;
        let records = self.interpreter_records.min(self.other_records);
        writeln!(
            f,
            "interpreter vs {other}: {records} records, {} fields + {} liveness tests per record, divergences {}",
            self.fields, self.live, self.divergences
        )?;
        if self.interpreter_records != self.other_records {
            writeln!(
                f,
                "records differ: interpreter {}, {other} {}",
                self.interpreter_records, self.other_records
            )?;
        }
        if let Some(d) = self.first() {
            writeln!(
                f,
                "first divergence: tick {}, {}: interpreter {}, {other} {}",
                d.tick,
                d.path,
                value(&d.interpreter),
                value(&d.other)
            )?;
            writeln!(f, "  interpreter at {}", at(&d.interpreter_at))?;
            writeln!(f, "  {other} at {}", at(&d.other_at))?;
            for p in &self.paths {
                let d = &p.first;
                let plural = if p.records == 1 { "" } else { "s" };
                writeln!(
                    f,
                    "  {}: first at tick {} (interpreter {}, {other} {}), {} record{plural}",
                    d.path,
                    d.tick,
                    value(&d.interpreter),
                    value(&d.other),
                    p.records
                )?;
            }
        }
        if let Some(tick) = self.tear_unallowed {
            writeln!(
                f,
                "{other} tear_unallowed: first at tick {tick}, a budget violation"
            )?;
        }
        if let Some(lag) = self.lag {
            writeln!(
                f,
                "{other} measured: lag frames {lag} (reported, not compared)"
            )?;
        }
        if !self.not_compared.is_empty() {
            writeln!(f, "not compared: {}", self.not_compared.join(", "))?;
        }
        Ok(())
    }
}
