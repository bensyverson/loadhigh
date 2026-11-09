//! One trace record per tick, from `ldh trace` and from the oracle's gbcli
//! side alike (06 ▸ Trace format; `spikes/s2/trace.md` ▸ Record, which the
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

use crate::json::{JsonError, compact};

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
    pub at: BTreeMap<String, BTreeMap<String, String>>,
    /// Reported, not compared; null on the interpreter's side.
    pub budget: Option<Budget>,
    pub camera: Camera,
    /// The write queue after the drain that applies the tick's frame,
    /// present when the program draws through it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display: Option<Display>,
    /// The cells of `ram` maps that the program lists as traced, by map then
    /// cell (`r11c19`), each its tile kind's index.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub maps: Option<BTreeMap<String, BTreeMap<String, RawValue>>>,
    /// The ROM's own measurements; null on the interpreter's side.
    pub measured: Option<Measured>,
    /// Each pool's live count.
    pub pools: BTreeMap<String, u32>,
    /// Each random stream's state (`default` for the scene's stream).
    pub rng: BTreeMap<String, u16>,
    pub scene: String,
    pub scene_fields: BTreeMap<String, RawValue>,
    /// `ticks` after the tick: record k's `tick` is k.
    pub tick: u32,
    pub vars: BTreeMap<String, RawValue>,
    /// The tick's writes to compared fields, in order, to localize a
    /// divergence (06 ▸ Trace format ▸ write log). Not compared.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wrote: Option<Vec<FieldWrite>>,
}

/// One live actor.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActorRecord {
    /// By field path, a record's fields flattened (`pos.x`, `body.hurt`).
    pub fields: BTreeMap<String, RawValue>,
    /// The slot's generation (`gen`), which a reference checks.
    #[serde(rename = "gen")]
    pub generation: u8,
    /// The kind's name, not its pool's.
    pub kind: String,
    /// The slot within its pool.
    pub slot: u8,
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
    /// 1 while a `double` map's flip is queued and not yet shown.
    pub pending: u8,
    /// Which background map shows.
    pub shown: u8,
    /// Drain stops that left a closed group's visible entries partly applied.
    pub tear: u32,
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
        compact(self)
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

    #[test]
    fn an_unknown_field_is_refused() {
        let extra = MINIMAL.replace(r#""tick": 1"#, r#""tick": 1, "ticks": 1"#);
        let err = TraceRecord::from_json_line(&extra).unwrap_err();
        assert!(err.to_string().contains("ticks"), "{err}");
    }
}
