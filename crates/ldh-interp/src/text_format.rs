//! How a text's pieces become glyphs: a number by its format, a run of
//! glyphs by its characters (03 ▸ Templates ▸ Formats), as far as the
//! text's room.

use ldh_ir::ast::{Glyph, Glyphs};

use crate::error::{Fault, R, Unsupported};
use crate::text::{HOLE_KIND, HoleKind};
use crate::value::Val;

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

/// The glyphs a text has shown so far, and its room: how many it may
/// show before its render stops. A text past the map's cells is outside
/// the map from any cell (question 465), so a render for a draw stops one
/// glyph past them and the draw raises `TextPastMap`; a chain of stored
/// texts each showing the one before twice would otherwise render 2^n
/// glyphs before any check (review rv118 F2).
///
/// A piece the renderer does not draw yet (a named glyph, a hole of a
/// type or format it does not draw) does not stop the render: its stop is
/// kept, and the render goes on, so a text past the room is past it
/// whatever order its pieces come in (review rv120 F1). A named glyph
/// takes its one cell; an undrawn hole, whose width is not known, none,
/// so a text counted past the room is past it however wide such a hole is.
pub(crate) struct Shown {
    glyphs: Vec<char>,
    room: usize,
    /// The first stop of a piece the renderer does not draw yet.
    undrawn: Option<Fault>,
}

/// What a named glyph stands as among a render's characters while it is
/// not drawn: only a text past its room, never drawn, keeps one.
const UNDRAWN_GLYPH: char = '\u{FFFD}';

impl Shown {
    pub(crate) fn new(room: usize) -> Shown {
        Shown {
            glyphs: Vec::new(),
            room,
            undrawn: None,
        }
    }

    /// The render's result: the glyphs, as far as one past the room, when
    /// they pass it, which a draw stops as `text_outside_map`; otherwise
    /// the stop of the first piece the renderer does not draw yet, if any.
    pub(crate) fn done(self) -> R<Vec<char>> {
        match self.undrawn {
            Some(stop) if !self.full() => Err(stop),
            _ => Ok(self.finish()),
        }
    }

    fn undrawn(&mut self, stop: Fault) {
        self.undrawn.get_or_insert(stop);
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

/// Where a text's pieces go as its holes are read: the glyphs a draw shows
/// ([`Shown`]), or the glyph runs a stored template copies from a local
/// (text_copies.rs ▸ Copied).
pub(crate) trait Sink {
    /// Whether the text has passed its room, so its reading stops.
    fn full(&self) -> bool;
    /// A run of glyphs.
    fn glyphs(&mut self, g: &Glyphs, at: &str) -> R<()>;
    /// A hole's value `v` that is not a text read in turn, by its kind and
    /// format.
    fn value(&mut self, v: &Val, kind: HoleKind, format: Option<&str>, at: &str) -> R<()>;
}

impl Sink for Shown {
    fn full(&self) -> bool {
        Shown::full(self)
    }

    fn glyphs(&mut self, g: &Glyphs, at: &str) -> R<()> {
        for glyph in &g.0 {
            match glyph {
                Glyph::Char(c) => self.glyphs.push(*c),
                Glyph::Named(_) => {
                    self.undrawn(Unsupported::new(NAMED_GLYPH, at).into());
                    self.glyphs.push(UNDRAWN_GLYPH);
                }
            }
        }
        Ok(())
    }

    fn value(&mut self, v: &Val, kind: HoleKind, format: Option<&str>, at: &str) -> R<()> {
        match (kind, v) {
            (HoleKind::Integer, Val::Num(n)) => match number(n.raw(), format, at) {
                Ok(s) => self.extend(s.chars()),
                Err(stop) => self.undrawn(stop),
            },
            _ => self.undrawn(Unsupported::new(HOLE_KIND, at).into()),
        }
        Ok(())
    }
}
