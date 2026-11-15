//! `deserialize_with` helpers that read a JSON object into a `BTreeMap` and
//! refuse a key that appears twice, as [`crate::OrderedMap`] and the record
//! structs' own fields do, where serde's `BTreeMap` keeps the last.

use std::collections::BTreeMap;
use std::fmt;
use std::marker::PhantomData;

use serde::de::{Deserialize, Deserializer, Error, MapAccess, Visitor};

/// A string-keyed object whose keys are distinct.
struct Unique<V>(BTreeMap<String, V>);

impl<'de, V: Deserialize<'de>> Deserialize<'de> for Unique<V> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        d.deserialize_map(UniqueVisitor(PhantomData))
    }
}

struct UniqueVisitor<V>(PhantomData<V>);

impl<'de, V: Deserialize<'de>> Visitor<'de> for UniqueVisitor<V> {
    type Value = Unique<V>;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a JSON object")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut access: A) -> Result<Self::Value, A::Error> {
        let mut out = BTreeMap::new();
        while let Some((k, v)) = access.next_entry::<String, V>()? {
            if out.contains_key(&k) {
                return Err(A::Error::custom(format!("duplicate key `{k}`")));
            }
            out.insert(k, v);
        }
        Ok(Unique(out))
    }
}

type Nested<V> = BTreeMap<String, BTreeMap<String, V>>;

fn flatten<V>(m: Unique<Unique<V>>) -> Nested<V> {
    m.0.into_iter().map(|(k, v)| (k, v.0)).collect()
}

/// A map with distinct keys.
pub(crate) fn map<'de, D, V>(d: D) -> Result<BTreeMap<String, V>, D::Error>
where
    D: Deserializer<'de>,
    V: Deserialize<'de>,
{
    Unique::deserialize(d).map(|m| m.0)
}

/// An optional map with distinct keys.
pub(crate) fn optional_map<'de, D, V>(d: D) -> Result<Option<BTreeMap<String, V>>, D::Error>
where
    D: Deserializer<'de>,
    V: Deserialize<'de>,
{
    Option::<Unique<V>>::deserialize(d).map(|m| m.map(|m| m.0))
}

/// A map of maps, each with distinct keys.
pub(crate) fn nested<'de, D, V>(d: D) -> Result<Nested<V>, D::Error>
where
    D: Deserializer<'de>,
    V: Deserialize<'de>,
{
    Unique::<Unique<V>>::deserialize(d).map(flatten)
}

/// An optional map of maps, each with distinct keys.
pub(crate) fn optional_nested<'de, D, V>(d: D) -> Result<Option<Nested<V>>, D::Error>
where
    D: Deserializer<'de>,
    V: Deserialize<'de>,
{
    Option::<Unique<Unique<V>>>::deserialize(d).map(|m| m.map(flatten))
}
