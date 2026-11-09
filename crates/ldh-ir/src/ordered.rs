//! A JSON object that keeps its keys in file order, for the layout map,
//! which is written in insertion order rather than sorted.

use std::fmt;
use std::marker::PhantomData;

use serde::de::{Deserialize, Deserializer, Error, MapAccess, Visitor};
use serde::ser::{Serialize, SerializeMap, Serializer};

/// String keys in the order they were read or pushed; a key appears once.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OrderedMap<V>(Vec<(String, V)>);

impl<V> OrderedMap<V> {
    pub const fn new() -> Self {
        OrderedMap(Vec::new())
    }

    /// Appends `key`; false, and nothing changes, when it is already present.
    pub fn push(&mut self, key: String, value: V) -> bool {
        if self.get(&key).is_some() {
            return false;
        }
        self.0.push((key, value));
        true
    }

    pub fn get(&self, key: &str) -> Option<&V> {
        self.0.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &V)> {
        self.0.iter().map(|(k, v)| (k.as_str(), v))
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl<V> Default for OrderedMap<V> {
    fn default() -> Self {
        OrderedMap::new()
    }
}

impl<V: Serialize> Serialize for OrderedMap<V> {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let mut map = s.serialize_map(Some(self.0.len()))?;
        for (k, v) in &self.0 {
            map.serialize_entry(k, v)?;
        }
        map.end()
    }
}

impl<'de, V: Deserialize<'de>> Deserialize<'de> for OrderedMap<V> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        d.deserialize_map(OrderedVisitor(PhantomData))
    }
}

struct OrderedVisitor<V>(PhantomData<V>);

impl<'de, V: Deserialize<'de>> Visitor<'de> for OrderedVisitor<V> {
    type Value = OrderedMap<V>;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a JSON object")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut access: A) -> Result<Self::Value, A::Error> {
        let mut out = OrderedMap::new();
        while let Some((k, v)) = access.next_entry::<String, V>()? {
            if out.get(&k).is_some() {
                return Err(A::Error::custom(format!("duplicate key `{k}`")));
            }
            out.0.push((k, v));
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_file_order_and_refuses_a_duplicate_key() {
        let m: OrderedMap<u8> = serde_json::from_str(r#"{"b": 1, "a": 2}"#).unwrap();
        assert_eq!(m.iter().collect::<Vec<_>>(), vec![("b", &1), ("a", &2)]);
        assert_eq!(serde_json::to_string(&m).unwrap(), r#"{"b":1,"a":2}"#);
        let dup = serde_json::from_str::<OrderedMap<u8>>(r#"{"a": 1, "a": 2}"#);
        assert!(dup.unwrap_err().to_string().contains("duplicate key `a`"));
    }

    #[test]
    fn push_refuses_a_key_already_present() {
        let mut m = OrderedMap::new();
        assert!(m.push("a".into(), 1));
        assert!(!m.push("a".into(), 2));
        assert_eq!((m.len(), m.get("a")), (1, Some(&1)));
    }
}
