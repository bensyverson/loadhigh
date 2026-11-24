//! One trace record per tick, from `ldh trace` and from the oracle's gbcli
//! side alike (06 ▸ Trace format; `project/design/trace.md` ▸ Record, which the
//! frozen traces follow).
//!
//! Record k is the state after tick k − 1 and there is no record 0
//! (trace.md ▸ Tick numbering). Values are raw two's-complement integers of
//! their 04 ▸ 6 type: `px` and `fx` in 256ths, `bool` 0 or 1, an enum its
//! index. Every map is keyed by name and serializes sorted, and the fields
//! are declared in sorted order, so a record has one spelling: Python's
//! `json.dumps(record, sort_keys=True)`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::json::{JsonError, compact_ascii};
use crate::unique;

/// A value as its type's raw bits (04 ▸ 6), read signed for a signed type.
pub type RawValue = i64;

/// The state after one tick.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TraceRecord {
    /// Live actors in spawn order; the order is not compared.
    pub actors: Vec<ActorRecord>,
    /// Each owner's trails' resume points, by owner (`Hero`, `Walker[0]`)
    /// then trail (`main`, `h1`): a source statement. Not compared.
    #[serde(deserialize_with = "unique::nested")]
    pub at: BTreeMap<String, BTreeMap<String, String>>,
    /// What each raster target the scene shows (`scroll.x`, `scroll.y`,
    /// `show`) gives the screen's lines: each line a band names, its value
    /// raw, by ascending line. Present when the scene shows a band.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "bands"
    )]
    pub bands: Option<BTreeMap<String, Vec<BandLine>>>,
    /// Reported, not compared; null on the interpreter's side.
    pub budget: Option<Budget>,
    pub camera: Camera,
    /// Each canvas's checksum and dirty tiles after the tick's phase 6,
    /// by name (06 ▸ Trace format ▸ Canvases in the trace), present in a
    /// program that declares a canvas, so every other trace is as it was.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "unique::optional_map"
    )]
    pub canvases: Option<BTreeMap<String, CanvasRecord>>,
    /// The write queue after the drain that applies the tick's frame,
    /// present when the program draws through it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display: Option<Display>,
    /// The cells of `ram` maps that the program lists as traced, by map then
    /// cell (`r11c19`), each its tile kind's index.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "unique::optional_nested"
    )]
    pub maps: Option<BTreeMap<String, BTreeMap<String, RawValue>>>,
    /// The ROM's own measurements; null on the interpreter's side.
    pub measured: Option<Measured>,
    /// The current song and its state (04 §7a ▸ Music), present only in
    /// a program that declares a `song`, so every other trace is as it was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub music: Option<MusicRecord>,
    /// Each pool's live count.
    #[serde(deserialize_with = "unique::map")]
    pub pools: BTreeMap<String, u32>,
    /// Each random stream's state (`default` for the scene's stream).
    #[serde(deserialize_with = "unique::map")]
    pub rng: BTreeMap<String, u16>,
    pub scene: String,
    #[serde(deserialize_with = "unique::map")]
    pub scene_fields: BTreeMap<String, RawValue>,
    /// The sound step's register writes for the tick, in order, as
    /// (address, value), present for a tick that published any (06 ▸
    /// Trace format ▸ Sound in the trace; ldh_target::sound).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sound: Option<Vec<(u16, u8)>>,
    /// Streaming's state after the tick's drain (06 ▸ Trace format ▸
    /// Streaming in the trace), present when the run asks for it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stream: Option<Stream>,
    /// `ticks` after the tick: record k's `tick` is k.
    pub tick: u32,
    #[serde(deserialize_with = "unique::map")]
    pub vars: BTreeMap<String, RawValue>,
    /// The tick's writes to compared fields, in order, to localize a
    /// divergence (06 ▸ Trace format ▸ write log). Not compared.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wrote: Option<Vec<FieldWrite>>,
}

/// One screen line a raster band names and the value it gives there,
/// `[line, value]` in JSON.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "(u8, RawValue)", into = "(u8, RawValue)")]
pub struct BandLine {
    pub line: u8,
    pub value: RawValue,
}

impl From<(u8, RawValue)> for BandLine {
    fn from((line, value): (u8, RawValue)) -> Self {
        BandLine { line, value }
    }
}

impl From<BandLine> for (u8, RawValue) {
    fn from(b: BandLine) -> Self {
        (b.line, b.value)
    }
}

/// `bands`, each target once and each target's lines ascending, so a
/// record has one spelling.
fn bands<'de, D>(d: D) -> Result<Option<BTreeMap<String, Vec<BandLine>>>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let bands = unique::optional_map::<D, Vec<BandLine>>(d)?;
    for (target, lines) in bands.iter().flatten() {
        if lines.windows(2).any(|w| w[0].line >= w[1].line) {
            return Err(serde::de::Error::custom(format!(
                "the lines of band target `{target}` must ascend, each once"
            )));
        }
    }
    Ok(bands)
}

/// One live actor.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActorRecord {
    /// By field path, a record's fields flattened (`pos.x`, `body.grounded`).
    #[serde(deserialize_with = "unique::map")]
    pub fields: BTreeMap<String, RawValue>,
    /// The slot's generation (`gen`), which a reference checks.
    #[serde(rename = "gen")]
    pub generation: u8,
    /// The kind's name, not its pool's.
    pub kind: String,
    /// The slot within its pool.
    pub slot: u8,
}

/// The music after a tick (04 §7a ▸ Music, Revision 1369): the current
/// song by name, none once stopped, and whether it plays.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MusicRecord {
    pub song: Option<String>,
    pub state: MusicState,
}

/// A song's state: `stopped` with no current song, else `playing` or
/// `paused` (its place kept).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MusicState {
    #[default]
    Stopped,
    Playing,
    Paused,
}

impl MusicState {
    /// Every state in its number's order: the ROM's byte (ldh-gb music.rs).
    pub const ALL: [MusicState; 3] = [MusicState::Stopped, MusicState::Playing, MusicState::Paused];

    /// The state's name, as the record spells it.
    pub fn name(self) -> &'static str {
        match self {
            MusicState::Stopped => "stopped",
            MusicState::Playing => "playing",
            MusicState::Paused => "paused",
        }
    }
}

/// One canvas in the record: [`crate::canvas::sum`] of its buffer and the
/// count of its dirty tiles, both compared.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CanvasRecord {
    pub dirty: u16,
    pub sum: u16,
}

/// The camera's position, in `px` raw.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Camera {
    pub x: RawValue,
    pub y: RawValue,
}

/// The write queue's program-level state (04 ▸ 7), compared.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Display {
    pub backlog: Backlog,
    /// The drains appends that found the queue full have asked for so far
    /// (04 §7 ▸ A full queue stalls the tick): each a lag frame on the
    /// ROM, which counts the requests its VBlank serves. Absent while 0,
    /// so a run that never blocks keeps the record's older shape.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub blocked: u32,
    /// 1 while a `double` map's flip is queued and not yet shown.
    pub pending: u8,
    /// Which background map shows.
    pub shown: u8,
    /// Drain stops that left a closed group's visible entries partly applied.
    pub tear: u32,
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

/// Streaming's state (04 §7 ▸ Tile data under `seamless`, and the
/// seamless fade), compared.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stream {
    /// The scene's `loading` as the next tick reads it.
    pub loading: bool,
    /// The seamless fade in progress, if one is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fade: Option<Fade>,
    /// The tiles still to stream, the stream set's and the parts'.
    pub tiles: u32,
    /// Each parted sprite's look and `pending`, by its name.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub sprites: BTreeMap<String, SpriteLook>,
}

/// A parted sprite's look, each part's variant by the part's name, and
/// whether its tiles are still to land (04 §7 ▸ Sprite parts).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpriteLook {
    pub variants: BTreeMap<String, String>,
    pub pending: bool,
}

/// A seamless fade: the shifts applied to the palettes as published, 0
/// to 3, and which part of the change the tick was.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fade {
    pub shifts: u8,
    pub phase: FadePhase,
}

/// The parts of a seamless fade: the old scene's N ticks, the new
/// scene's ticks while it is `loading`, and its N fade-in ticks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FadePhase {
    Out,
    Blank,
    In,
}

/// Bytes queued in each lane.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Backlog {
    pub double: u32,
    pub visible: u32,
}

/// The ROM's measurements (06 ▸ Trace format): reported, never compared;
/// `tear_unallowed > 0` fails the run.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Measured {
    pub lag: u32,
    pub lcd_off: u32,
    pub tear_unallowed: u32,
}

/// The tick's cost (06 ▸ Trace format): reported, never compared.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Budget {
    pub entries: u32,
    pub oam_lines_over: u32,
    pub queue_bytes: u32,
}

/// One write in a tick's log: the field's path and the statement that
/// wrote it, `[path, statement]` in JSON.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "(String, String)", into = "(String, String)")]
pub struct FieldWrite {
    pub path: String,
    pub statement: String,
}

impl From<(String, String)> for FieldWrite {
    fn from((path, statement): (String, String)) -> Self {
        FieldWrite { path, statement }
    }
}

impl From<FieldWrite> for (String, String) {
    fn from(w: FieldWrite) -> Self {
        (w.path, w.statement)
    }
}

impl TraceRecord {
    /// One line of a trace file, without its newline.
    pub fn from_json_line(line: &str) -> Result<Self, JsonError> {
        Ok(serde_json::from_str(line)?)
    }

    /// The record as one line, without a newline: the same record always
    /// gives the same bytes.
    pub fn to_json_line(&self) -> String {
        compact_ascii(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MINIMAL: &str = r#"{"actors": [], "at": {"A": {"main": "yield"}}, "budget": null, "camera": {"x": 0, "y": 0}, "measured": null, "pools": {}, "rng": {"default": 1}, "scene": "A", "scene_fields": {}, "tick": 1, "vars": {"by": -3}}"#;

    #[test]
    fn optional_parts_are_absent_until_present() {
        let r = TraceRecord::from_json_line(MINIMAL).unwrap();
        assert_eq!(
            (r.display, r.maps.as_ref(), r.wrote.as_ref()),
            (None, None, None)
        );
        assert_eq!(r.to_json_line(), MINIMAL);
        let mut r = r;
        r.wrote = Some(vec![]);
        r.measured = Some(Measured {
            lag: 2,
            lcd_off: 1,
            tear_unallowed: 0,
        });
        let line = r.to_json_line();
        assert!(line.contains(r#""measured": {"lag": 2, "lcd_off": 1, "tear_unallowed": 0}"#));
        assert!(line.ends_with(r#""wrote": []}"#), "{line}");
        assert_eq!(TraceRecord::from_json_line(&line).unwrap(), r);
    }

    /// A key twice in any of a record's maps is refused, as OrderedMap and
    /// the struct fields refuse theirs, rather than taken last-wins.
    #[test]
    fn a_duplicate_key_in_any_map_is_refused() {
        let actor = r#"{"fields": {"hp": 1, "hp": 2}, "gen": 0, "kind": "K", "slot": 0}"#;
        let cases = [
            (r#""vars": {"by": -3}"#, r#""vars": {"by": -3, "by": 5}"#),
            (r#""pools": {}"#, r#""pools": {"P": 1, "P": 1}"#),
            (
                r#""rng": {"default": 1}"#,
                r#""rng": {"default": 1, "default": 2}"#,
            ),
            (
                r#""scene_fields": {}"#,
                r#""scene_fields": {"a": 1, "a": 1}"#,
            ),
            (
                r#""at": {"A": {"main": "yield"}}"#,
                r#""at": {"A": {"main": "yield"}, "A": {}}"#,
            ),
            (
                r#""at": {"A": {"main": "yield"}}"#,
                r#""at": {"A": {"main": "x", "main": "y"}}"#,
            ),
            (r#""actors": []"#, &format!(r#""actors": [{actor}]"#)),
            (
                r#""measured": null"#,
                r#""maps": {"m": {"r0c0": 1, "r0c0": 2}}, "measured": null"#,
            ),
            (
                r#""measured": null"#,
                r#""maps": {"m": {}, "m": {}}, "measured": null"#,
            ),
        ];
        for (from, to) in cases {
            let line = MINIMAL.replace(from, to);
            assert_ne!(line, MINIMAL, "{to}");
            let err = TraceRecord::from_json_line(&line).expect_err(to);
            assert!(err.to_string().contains("duplicate key"), "{to}: {err}");
        }
        let maps = MINIMAL.replace(
            r#""measured": null"#,
            r#""maps": {"m": {"r0c0": 1}}, "measured": null"#,
        );
        let r = TraceRecord::from_json_line(&maps).expect("the control parses");
        assert_eq!(r.to_json_line(), maps);
    }

    /// Trace lines are `json.dumps(record, sort_keys=True)`, which escapes
    /// non-ASCII (`ensure_ascii`); a raw non-ASCII line reads, and writes
    /// back escaped.
    #[test]
    fn a_record_writes_non_ascii_escaped() {
        let raw = MINIMAL.replace(r#""scene": "A""#, "\"scene\": \"Caf\u{e9}\"");
        let r = TraceRecord::from_json_line(&raw).unwrap();
        let escaped = MINIMAL.replace(
            r#""scene": "A""#,
            &format!("\"scene\": \"Caf{}u00e9\"", '\\'),
        );
        assert_eq!(r.to_json_line(), escaped);
    }

    #[test]
    fn an_unknown_field_is_refused() {
        let extra = MINIMAL.replace(r#""tick": 1"#, r#""tick": 1, "ticks": 1"#);
        let err = TraceRecord::from_json_line(&extra).unwrap_err();
        assert!(err.to_string().contains("ticks"), "{err}");
    }
}
