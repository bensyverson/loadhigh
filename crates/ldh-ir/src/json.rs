//! The two JSON spellings the frozen files use, so that the same value
//! always serializes to the same bytes (07 ▸ Determinism): Python's
//! `json.dumps` defaults (`", "` between items, `": "` after a key) and its
//! `indent=2`. Non-ASCII is written as itself.

use std::fmt;

use serde::Serialize;
use serde_json::ser::{Formatter, PrettyFormatter, Serializer};

/// A file or line that is not valid JSON for its type.
#[derive(Debug)]
pub struct JsonError(serde_json::Error);

impl fmt::Display for JsonError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl std::error::Error for JsonError {}

impl From<serde_json::Error> for JsonError {
    fn from(e: serde_json::Error) -> Self {
        JsonError(e)
    }
}

/// `json.dumps(value)`: one line, `", "` and `": "`.
pub(crate) fn compact<T: Serialize + ?Sized>(value: &T) -> String {
    write(value, SpacedCompact)
}

/// `json.dumps(value, indent=2)`.
pub(crate) fn pretty<T: Serialize + ?Sized>(value: &T) -> String {
    write(value, PrettyFormatter::with_indent(b"  "))
}

fn write<T: Serialize + ?Sized, F: Formatter>(value: &T, formatter: F) -> String {
    let mut out = Vec::new();
    let mut ser = Serializer::with_formatter(&mut out, formatter);
    // These types hold strings, integers and maps with string keys, which
    // always serialize.
    value
        .serialize(&mut ser)
        .expect("ldh-ir's types always serialize");
    String::from_utf8(out).expect("serde_json writes UTF-8")
}

/// serde_json's compact form with Python's separators.
struct SpacedCompact;

impl Formatter for SpacedCompact {
    fn begin_array_value<W: ?Sized + std::io::Write>(
        &mut self,
        writer: &mut W,
        first: bool,
    ) -> std::io::Result<()> {
        if first {
            Ok(())
        } else {
            writer.write_all(b", ")
        }
    }

    fn begin_object_key<W: ?Sized + std::io::Write>(
        &mut self,
        writer: &mut W,
        first: bool,
    ) -> std::io::Result<()> {
        if first {
            Ok(())
        } else {
            writer.write_all(b", ")
        }
    }

    fn begin_object_value<W: ?Sized + std::io::Write>(
        &mut self,
        writer: &mut W,
    ) -> std::io::Result<()> {
        writer.write_all(b": ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    #[test]
    fn compact_spaces_items_and_keys_as_python_does() {
        let m = BTreeMap::from([("b", vec![1, 2]), ("a", vec![])]);
        assert_eq!(compact(&m), r#"{"a": [], "b": [1, 2]}"#);
    }

    #[test]
    fn pretty_indents_by_two_and_keeps_empty_containers_inline() {
        let m = BTreeMap::from([("a", vec![1]), ("b", vec![])]);
        assert_eq!(pretty(&m), "{\n  \"a\": [\n    1\n  ],\n  \"b\": []\n}");
    }

    #[test]
    fn non_ascii_is_written_as_itself() {
        assert_eq!(compact("04 \u{a7}11"), "\"04 \u{a7}11\"");
    }
}
