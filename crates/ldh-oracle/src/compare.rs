//! Comparison: two traces of one program, record by record, over ldh-ir's
//! trace types alone, so it knows no target (07 ▸ Rust workspace, the
//! target seam). The other side is whatever a harness made from a target:
//! a trace whose records carry only the fields its layout names.
//!
//! Record k is the state after tick k − 1, and a divergence is named by
//! that number, the record's `tick` (`spikes/s2/trace.md` ▸ Tick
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
/// `rng.<stream>`, `maps.<map>.<cell>`.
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
    out.insert("scene".into(), FieldValue::Name(rec.scene.clone()));
    out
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
}

impl Comparison {
    /// The first divergence, the one that names the bug.
    pub fn first(&self) -> Option<&Divergence> {
        self.paths.first().map(|p| &p.first)
    }

    /// True when every compared field agrees at every record and both runs
    /// have as many records.
    pub fn agrees(&self) -> bool {
        self.divergences == 0 && self.interpreter_records == self.other_records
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
    for (ours, theirs) in interpreter.iter().zip(other) {
        let a = flatten(ours);
        let b = flatten(theirs);
        traced.extend(a.keys().cloned());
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
        for owner in &scope.live {
            let (x, y) = (live_in(&a, owner), live_in(&b, owner));
            if x != y {
                let bit = |l: bool| Some(FieldValue::Int(l.into()));
                diverge(format!("{owner}.live"), bit(x), bit(y));
            }
        }
        for path in &scope.fields {
            if let Some(owner) = owner_of(path)
                && scope.live.contains(owner)
                && !(live_in(&a, owner) && live_in(&b, owner))
            {
                continue;
            }
            let (x, y) = (a.get(path), b.get(path));
            if x != y {
                diverge(path.clone(), x.cloned(), y.cloned());
            }
        }
        for (name, owners) in &scope.counted {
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
        if !self.not_compared.is_empty() {
            writeln!(f, "not compared: {}", self.not_compared.join(", "))?;
        }
        Ok(())
    }
}
