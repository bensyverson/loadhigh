//! The two JSON spellings the frozen files use, so that the same value
//! always serializes to the same bytes (07 ▸ Determinism): Python's
//! `json.dumps` defaults (`", "` between items, `": "` after a key) and its
//! `indent=2`. Non-ASCII is written as itself, as `ensure_ascii=False`
//! writes layout and input files, except in trace lines, which keep
//! Python's default and escape it.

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

/// `json.dumps(value)` with its default `ensure_ascii=True`, as trace lines
/// are written: every character outside space to tilde escaped.
pub(crate) fn compact_ascii<T: Serialize + ?Sized>(value: &T) -> String {
    write(value, AsciiCompact)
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

/// [`SpacedCompact`] that escapes as Python's `ensure_ascii` does.
struct AsciiCompact;

impl Formatter for AsciiCompact {
    fn begin_array_value<W: ?Sized + std::io::Write>(
        &mut self,
        writer: &mut W,
        first: bool,
    ) -> std::io::Result<()> {
        SpacedCompact.begin_array_value(writer, first)
    }

    fn begin_object_key<W: ?Sized + std::io::Write>(
        &mut self,
        writer: &mut W,
        first: bool,
    ) -> std::io::Result<()> {
        SpacedCompact.begin_object_key(writer, first)
    }

    fn begin_object_value<W: ?Sized + std::io::Write>(
        &mut self,
        writer: &mut W,
    ) -> std::io::Result<()> {
        SpacedCompact.begin_object_value(writer)
    }

    /// serde_json hands over the runs it does not escape itself (it has
    /// already written `"`, `\` and the control characters); of those,
    /// Python escapes DEL and everything past it, by UTF-16 unit.
    fn write_string_fragment<W: ?Sized + std::io::Write>(
        &mut self,
        writer: &mut W,
        fragment: &str,
    ) -> std::io::Result<()> {
        for c in fragment.chars() {
            if (' '..='~').contains(&c) {
                writer.write_all(&[c as u8])?;
            } else {
                for unit in c.encode_utf16(&mut [0; 2]) {
                    write!(writer, "\\u{unit:04x}")?;
                }
            }
        }
        Ok(())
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

    /// `json.dumps(s)` with its default `ensure_ascii=True`: everything
    /// outside space to tilde as `\uXXXX` in lowercase hex, an astral
    /// character as its surrogate pair, the short escapes as serde_json
    /// already writes them. Built from parts so no editor turns an escape
    /// into its character (project/gotchas.md).
    #[test]
    fn ascii_escapes_non_ascii_as_python_does() {
        let u = |hex: &str| format!("{}u{hex}", '\\');
        let want = format!(
            "\"Caf{} {}{} {} {}n{}\"",
            u("00e9"),
            u("d83d"),
            u("de00"),
            u("007f"),
            '\\',
            u("0001"),
        );
        assert_eq!(compact_ascii("Caf\u{e9} \u{1f600} \u{7f} \n\u{1}"), want);
        assert_eq!(compact_ascii("plain ~"), "\"plain ~\"");
    }
}
