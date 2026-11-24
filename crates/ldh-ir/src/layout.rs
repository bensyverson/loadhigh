//! The layout map: the ROM side's map from each compared trace path to an
//! address and a type (06 ▸ The target seam; `project/design/trace.md` ▸ Layout
//! file), with the `$` keys trace.md and S0 add. Items keep file order, so
//! a layout reads and writes back unchanged.

use std::fmt;
use std::str::FromStr;

use ldh_tables::Scalar;
use serde::de::{Deserialize, Deserializer, Error, MapAccess, Visitor};
use serde::ser::{Serialize, SerializeMap, Serializer};

use crate::address::Address;
use crate::json::{JsonError, pretty};
use crate::ordered::OrderedMap;

/// A whole layout file.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Layout {
    pub items: Vec<LayoutItem>,
}

/// One top-level key of a layout.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LayoutItem {
    /// A compared path (`vars.lives`, `actors.Hero[0].pos.x`) and where its
    /// value lives.
    Field { path: String, spec: FieldSpec },
    /// `$ready`: a gbcli expression that holds once the ROM is initialized.
    Ready(String),
    /// `$live`: each actor slot's kind byte.
    Live(OrderedMap<Address>),
    /// `$pools`: each pool's slots, as actor paths.
    Pools(OrderedMap<Vec<String>>),
    /// `$at`: each owner's trail records.
    At(OrderedMap<TrailAddresses>),
    /// `$excluded`: paths deliberately not compared, with why.
    Excluded(OrderedMap<String>),
    /// `$scoped`: a path, or a prefix ending in `.`, compared only while
    /// both sides are in the named scene, or in one scene of a list.
    Scoped(OrderedMap<ScopedScenes>),
    /// `$display`: where the `display` fields live and how to read them.
    Display(OrderedMap<DisplayField>),
    /// `$measured`: the ROM's counters.
    Measured(OrderedMap<Address>),
    /// `$sound`: the hardware layer's sound step, whose register writes
    /// are a record's `sound` (06 ▸ Trace format ▸ Sound in the trace).
    Sound(SoundWriter),
    /// `$canvases`: each canvas's buffer and dirty bits, by name, which
    /// a record's `canvases` is computed from (06 ▸ Trace format ▸
    /// Canvases in the trace).
    Canvases(OrderedMap<CanvasSpec>),
    /// A key starting with `_`: a note for readers, ignored.
    Note { key: String, text: String },
}

/// Where a canvas's state lives: its buffer of `bytes` bytes, and its
/// dirty bits, a bit a tile, tile `t` bit `t % 8` of byte `t / 8`, for
/// `tiles` tiles.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CanvasSpec {
    pub buffer: Address,
    pub bytes: u16,
    pub dirty: Address,
    pub tiles: u16,
}

/// The scenes a `$scoped` entry is compared in: one scene's name (S2's
/// form), or a list of them, for state that several scenes' arms of the
/// union hold and the others overlay (06 ▸ The target seam).
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(untagged)]
pub enum ScopedScenes {
    One(String),
    Many(Vec<String>),
}

impl ScopedScenes {
    /// The scenes, in the order written.
    pub fn names(&self) -> &[String] {
        match self {
            ScopedScenes::One(s) => std::slice::from_ref(s),
            ScopedScenes::Many(v) => v,
        }
    }
}

/// A compared value's address and type.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FieldSpec {
    pub address: Address,
    #[serde(rename = "type")]
    pub ty: FieldType,
    /// A union payload field's variant: the value is read only while its
    /// union's tag holds it (06 ▸ Trace format ▸ Unions).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<FieldWhen>,
}

/// The variant a payload field belongs to: the layout path of its union's
/// tag and the variant's index, which that path must read for the field
/// to be in the record. A nested union's tag has its own `when`, so a
/// field deeper down is read only while every tag above it holds.
///
/// `above` names those enclosing variants, outermost first, so a field is
/// told from its twin under another variant of an outer union (two
/// variants may each hold a union of one type at one name: the inner tag's
/// path and variant alone are then the same for both).
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FieldWhen {
    pub field: String,
    pub is: u8,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub above: Vec<FieldWhen>,
}

impl FieldWhen {
    /// Every variant the field waits on, outermost first, this one last.
    pub fn chain(&self) -> impl Iterator<Item = (&str, u8)> {
        self.above
            .iter()
            .map(|w| (w.field.as_str(), w.is))
            .chain(std::iter::once((self.field.as_str(), self.is)))
    }
}

/// A layout type: a scalar, or `enum:A,B,…` listing the members in order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FieldType {
    Scalar(Scalar),
    Enum(Vec<String>),
}

/// A `display` field's address, type and how its bytes become the value.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DisplayField {
    pub address: Address,
    #[serde(rename = "type")]
    pub ty: FieldType,
    pub how: DisplayRead,
}

/// The sound step's code, `from` up to but not including `to`: the
/// audio log's rows whose writer's PC lies there are the step's writes,
/// told apart from a music driver's (06 ▸ Trace format ▸ Sound in the
/// trace). A tick's writes land in the VBlank after it publishes, so a
/// record's are read at the next boundary, as `$display`'s are.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SoundWriter {
    pub from: Address,
    pub to: Address,
}

/// How a `display` field is read (S0's retired `compare.py`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DisplayRead {
    /// The value itself.
    Exact,
    /// Bit 3 of the byte (the BG map select).
    Bit3,
    /// 1 when the value is 0: compared as empty or not.
    Empty,
}

/// An owner's trail records: a list in trail order, or by name (a trail
/// name, or for the scene owner a scene name and `*`).
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(untagged)]
pub enum TrailAddresses {
    List(Vec<Address>),
    Named(OrderedMap<Address>),
}

/// A `type` that is not a scalar or `enum:…`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BadFieldType(pub String);

impl fmt::Display for BadFieldType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "`{}` is not a scalar type or `enum:A,B,…`", self.0)
    }
}

impl FromStr for FieldType {
    type Err = BadFieldType;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let bad = || BadFieldType(s.to_owned());
        match s.strip_prefix("enum:") {
            Some(members) => {
                let members: Vec<String> = members.split(',').map(str::to_owned).collect();
                if members.iter().any(String::is_empty) {
                    return Err(bad());
                }
                Ok(FieldType::Enum(members))
            }
            None => s.parse().map(FieldType::Scalar).map_err(|_| bad()),
        }
    }
}

impl fmt::Display for FieldType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FieldType::Scalar(t) => f.write_str(t.name()),
            FieldType::Enum(members) => write!(f, "enum:{}", members.join(",")),
        }
    }
}

impl Serialize for FieldType {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for FieldType {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        s.parse().map_err(|e: BadFieldType| D::Error::custom(e))
    }
}

impl Layout {
    pub fn from_json(text: &str) -> Result<Self, JsonError> {
        Ok(serde_json::from_str(text)?)
    }

    /// The file's text, with its newline: `json.dumps(layout, indent=2)`
    /// with the keys in item order.
    pub fn to_json(&self) -> String {
        pretty(self) + "\n"
    }

    /// The compared paths and their specs, in file order.
    pub fn fields(&self) -> impl Iterator<Item = (&str, &FieldSpec)> {
        self.items.iter().filter_map(|i| match i {
            LayoutItem::Field { path, spec } => Some((path.as_str(), spec)),
            _ => None,
        })
    }

    /// `$ready`, if the layout gives one.
    pub fn ready(&self) -> Option<&str> {
        self.items.iter().find_map(|i| match i {
            LayoutItem::Ready(r) => Some(r.as_str()),
            _ => None,
        })
    }
}

impl Serialize for Layout {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let mut map = s.serialize_map(Some(self.items.len()))?;
        for item in &self.items {
            match item {
                LayoutItem::Field { path, spec } => map.serialize_entry(path, spec)?,
                LayoutItem::Ready(r) => map.serialize_entry(READY, r)?,
                LayoutItem::Live(m) => map.serialize_entry(LIVE, m)?,
                LayoutItem::Pools(m) => map.serialize_entry(POOLS, m)?,
                LayoutItem::At(m) => map.serialize_entry(AT, m)?,
                LayoutItem::Excluded(m) => map.serialize_entry(EXCLUDED, m)?,
                LayoutItem::Scoped(m) => map.serialize_entry(SCOPED, m)?,
                LayoutItem::Display(m) => map.serialize_entry(DISPLAY, m)?,
                LayoutItem::Measured(m) => map.serialize_entry(MEASURED, m)?,
                LayoutItem::Sound(w) => map.serialize_entry(SOUND, w)?,
                LayoutItem::Canvases(m) => map.serialize_entry(CANVASES, m)?,
                LayoutItem::Note { key, text } => map.serialize_entry(key, text)?,
            }
        }
        map.end()
    }
}

const READY: &str = "$ready";
const LIVE: &str = "$live";
const POOLS: &str = "$pools";
const AT: &str = "$at";
const EXCLUDED: &str = "$excluded";
const SCOPED: &str = "$scoped";
const DISPLAY: &str = "$display";
const MEASURED: &str = "$measured";
const SOUND: &str = "$sound";
const CANVASES: &str = "$canvases";

/// The `$measured` counter of scene starts, a u16 the ROM bumps each time
/// a scene starts, a restart included: `ldh measure` exempts a tick that
/// moves it (06 ▸ Budgets; review rv116 F1). Not a trace field, so the
/// oracle reads nothing for it.
pub const SCENE_STARTS: &str = "scene_starts";

impl<'de> Deserialize<'de> for Layout {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        d.deserialize_map(LayoutVisitor)
    }
}

struct LayoutVisitor;

impl<'de> Visitor<'de> for LayoutVisitor {
    type Value = Layout;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a layout object")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut access: A) -> Result<Layout, A::Error> {
        let mut items = Vec::new();
        let mut keys = std::collections::BTreeSet::new();
        while let Some(key) = access.next_key::<String>()? {
            if !keys.insert(key.clone()) {
                return Err(A::Error::custom(format!("duplicate key `{key}`")));
            }
            let item = match key.as_str() {
                READY => LayoutItem::Ready(access.next_value()?),
                LIVE => LayoutItem::Live(access.next_value()?),
                POOLS => LayoutItem::Pools(access.next_value()?),
                AT => LayoutItem::At(access.next_value()?),
                EXCLUDED => LayoutItem::Excluded(access.next_value()?),
                SCOPED => LayoutItem::Scoped(access.next_value()?),
                DISPLAY => LayoutItem::Display(access.next_value()?),
                MEASURED => LayoutItem::Measured(access.next_value()?),
                SOUND => LayoutItem::Sound(access.next_value()?),
                CANVASES => LayoutItem::Canvases(access.next_value()?),
                k if k.starts_with('$') => {
                    return Err(A::Error::custom(format!("unknown layout key `{k}`")));
                }
                k if k.starts_with('_') => LayoutItem::Note {
                    text: access.next_value()?,
                    key,
                },
                _ => LayoutItem::Field {
                    spec: access.next_value()?,
                    path: key,
                },
            };
            items.push(item);
        }
        Ok(Layout { items })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn field_types_parse_and_print_back() {
        for text in ["u8", "px", "bool", "enum:A,B", "enum:Title,Play,Result"] {
            let t: FieldType = text.parse().unwrap();
            assert_eq!(t.to_string(), text);
        }
        assert_eq!("fx".parse(), Ok(FieldType::Scalar(Scalar::Fx)));
        let e = FieldType::Enum(vec!["Level".into(), "GameOver".into()]);
        assert_eq!("enum:Level,GameOver".parse(), Ok(e));
        for bad in ["u64", "enum:", "enum:A,,B", "enum", "Enum:A"] {
            assert_eq!(
                bad.parse::<FieldType>(),
                Err(BadFieldType(bad.into())),
                "{bad}"
            );
        }
    }

    #[test]
    fn a_payload_fields_variant_round_trips_and_is_left_out_when_absent() {
        let text = "{\n  \"vars.u.k\": {\n    \"address\": \"$C011\",\n    \"type\": \"u8\",\n    \"when\": {\n      \"field\": \"vars.u\",\n      \"is\": 1\n    }\n  }\n}\n";
        let layout = Layout::from_json(text).unwrap();
        let (_, spec) = layout.fields().next().unwrap();
        assert_eq!(
            spec.when,
            Some(FieldWhen {
                field: "vars.u".into(),
                is: 1,
                above: Vec::new()
            })
        );
        assert_eq!(layout.to_json(), text);
        let plain =
            "{\n  \"vars.n\": {\n    \"address\": \"$C011\",\n    \"type\": \"u8\"\n  }\n}\n";
        assert_eq!(Layout::from_json(plain).unwrap().to_json(), plain);
    }

    #[test]
    fn enclosing_variants_round_trip_outermost_first() {
        let text = "{\n  \"vars.o.m.x\": {\n    \"address\": \"$C012\",\n    \"type\": \"u8\",\n    \"when\": {\n      \"field\": \"vars.o.m\",\n      \"is\": 0,\n      \"above\": [\n        {\n          \"field\": \"vars.o\",\n          \"is\": 1\n        }\n      ]\n    }\n  }\n}\n";
        let layout = Layout::from_json(text).unwrap();
        let (_, spec) = layout.fields().next().unwrap();
        let w = spec.when.as_ref().unwrap();
        assert_eq!(
            w.chain().collect::<Vec<_>>(),
            [("vars.o", 1), ("vars.o.m", 0)]
        );
        assert_eq!(layout.to_json(), text);
    }

    #[test]
    fn items_keep_file_order_and_unknown_dollar_keys_are_refused() {
        let text = "{\n  \"ticks\": {\n    \"address\": \"wTicks\",\n    \"type\": \"u32\"\n  },\n  \"$ready\": \"pc == MainLoop\",\n  \"_about\": \"a note\"\n}\n";
        let layout = Layout::from_json(text).unwrap();
        assert_eq!(layout.ready(), Some("pc == MainLoop"));
        assert_eq!(
            layout.fields().map(|(p, _)| p).collect::<Vec<_>>(),
            ["ticks"]
        );
        assert!(matches!(layout.items[2], LayoutItem::Note { .. }));
        assert_eq!(layout.to_json(), text);
        let err = Layout::from_json(r#"{"$unknown": 1}"#).unwrap_err();
        assert!(err.to_string().contains("$unknown"), "{err}");
        let dup = Layout::from_json(r#"{"$ready": "a", "$ready": "b"}"#).unwrap_err();
        assert!(dup.to_string().contains("duplicate key"), "{dup}");
    }
}
