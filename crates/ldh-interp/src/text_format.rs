//! How a text's pieces become glyphs: a number by its format, a run of
//! glyphs by its characters (03 ▸ Templates ▸ Formats), as far as the
//! text's room.

use ldh_ir::ast::{Glyph, Glyphs};

use crate::error::{R, Unsupported};

/// What a hole's format the renderer does not draw stops as.
pub(crate) const HOLE_FORMAT: &str = "a text hole's format the interpreter does not draw";
/// What a named glyph stops as: the interpreter's cells hold characters,
/// and no font's names reach it yet.
pub(crate) const NAMED_GLYPH: &str = "a named glyph (`\\g{name}`)";

/// An integer in decimal by its format (03 ▸ Templates ▸ Formats): none
/// for its digits, `+` signed, `N` right-aligned in N cells, `0N`
/// zero-padded to N after its sign; a wider number keeps every digit.
pub(crate) fn number(raw: i64, format: Option<&str>, at: &str) -> R<String> {
    let Some(f) = format else {
        return Ok(raw.to_string());
    };
    if f == "+" {
        return Ok(format!("{raw:+}"));
    }
    let width = |s: &str| {
        s.parse::<usize>()
            .ok()
            .filter(|_| s.bytes().all(|b| b.is_ascii_digit()))
    };
    match (f.strip_prefix('0'), width(f)) {
        (Some(rest), _) if !rest.is_empty() => match width(rest) {
            Some(w) => Ok(format!("{raw:0w$}")),
            None => Err(Unsupported::new(HOLE_FORMAT, at).into()),
        },
        (_, Some(w)) => Ok(format!("{raw:>w$}")),
        _ => Err(Unsupported::new(HOLE_FORMAT, at).into()),
    }
}

/// The characters glyphs `g` draw, one a glyph, its escapes already read
/// by the checker; a named glyph is not drawn yet.
pub(crate) fn chars(g: &Glyphs, at: &str) -> R<Vec<char>> {
    g.0.iter()
        .map(|g| match g {
            Glyph::Char(c) => Ok(*c),
            Glyph::Named(_) => Err(Unsupported::new(NAMED_GLYPH, at).into()),
        })
        .collect()
}

/// The glyphs a text has shown so far, and its room: how many it may
/// show before its render stops. A text past the map's cells is outside
/// the map from any cell (question 465), so a render for a draw stops one
/// glyph past them and the draw raises `TextPastMap`; a chain of stored
/// texts each showing the one before twice would otherwise render 2^n
/// glyphs before any check (review rv118 F2).
pub(crate) struct Shown {
    glyphs: Vec<char>,
    room: usize,
}

impl Shown {
    pub(crate) fn new(room: usize) -> Shown {
        Shown {
            glyphs: Vec::new(),
            room,
        }
    }

    /// Whether the text has passed its room, so its render stops.
    pub(crate) fn full(&self) -> bool {
        self.glyphs.len() > self.room
    }

    pub(crate) fn extend(&mut self, g: impl IntoIterator<Item = char>) {
        self.glyphs.extend(g);
    }

    /// The glyphs shown, at most one past the room.
    pub(crate) fn finish(mut self) -> Vec<char> {
        self.glyphs.truncate(self.room.saturating_add(1));
        self.glyphs
    }
}
