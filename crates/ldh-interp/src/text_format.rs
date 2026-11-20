//! How a text's pieces become glyphs: a number by its format, a run of
//! glyphs by its characters (03 ▸ Templates ▸ Formats), as far as the
//! text's room.

use ldh_ir::ast::{Glyph, Glyphs};
use ldh_tables::{MAX_DECIMALS, Value, fixed_places, fixed_shortest};

use crate::error::{Fault, R, Unsupported};
use crate::text::{HOLE_KIND, HoleKind};
use crate::value::Val;

/// What a hole's format the renderer does not draw stops as.
pub(crate) const HOLE_FORMAT: &str = "a text hole's format the interpreter does not draw";
/// What a named glyph stops as: the interpreter's cells hold characters,
/// and no font's names reach it yet.
pub(crate) const NAMED_GLYPH: &str = "a named glyph (`\\g{name}`)";

/// What a hole of kind `kind` shows of scalar `n` by its format (03 ▸
/// Templates ▸ Formats; question 789); None for a kind that is not a
/// scalar's. A `bool` shows `true` or `false` and takes no format.
pub(crate) fn scalar(
    kind: HoleKind,
    n: Value,
    format: Option<&str>,
    at: &str,
) -> Option<R<String>> {
    Some(match kind {
        HoleKind::Integer => number(n.raw(), false, format, at),
        HoleKind::Fixed => number(n.raw(), true, format, at),
        HoleKind::Bool => match format {
            None => Ok(if n.raw() != 0 { "true" } else { "false" }.to_owned()),
            Some(_) => Err(Unsupported::new(HOLE_FORMAT, at).into()),
        },
        _ => return None,
    })
}

/// A number in decimal by its format: none for its digits (an integer's,
/// or a fixed-point value's shortest decimal that reads back to it, raw in
/// 256ths), `+` signed, `N` right-aligned in N cells, `0N` zero-padded to
/// N after its sign, and on a fixed-point value `.N` N decimals rounded
/// half away from zero; a wider number keeps every digit.
fn number(raw: i64, fixed: bool, format: Option<&str>, at: &str) -> R<String> {
    let bare = if fixed {
        fixed_shortest(raw)
    } else {
        raw.to_string()
    };
    let Some(f) = format else {
        return Ok(bare);
    };
    let unsupported = || Unsupported::new(HOLE_FORMAT, at).into();
    if f == "+" {
        return Ok(if bare.starts_with('-') {
            bare
        } else {
            format!("+{bare}")
        });
    }
    if let Some(places) = f.strip_prefix('.') {
        let n = digits(places)
            .and_then(|n| u32::try_from(n).ok())
            .filter(|&n| fixed && places.len() == 1 && n <= MAX_DECIMALS)
            .ok_or_else(unsupported)?;
        return Ok(fixed_places(raw, n));
    }
    match (f.strip_prefix('0'), digits(f)) {
        (Some(rest), _) if !rest.is_empty() => {
            let w = digits(rest).ok_or_else(unsupported)?;
            let (sign, body) = bare.split_at(usize::from(bare.starts_with('-')));
            let zeros = w.saturating_sub(bare.len());
            Ok(format!("{sign}{}{body}", "0".repeat(zeros)))
        }
        (_, Some(w)) => Ok(format!("{bare:>w$}")),
        _ => Err(unsupported()),
    }
}

/// The width `s` spells: one or more decimal digits.
fn digits(s: &str) -> Option<usize> {
    s.parse::<usize>()
        .ok()
        .filter(|_| s.bytes().all(|b| b.is_ascii_digit()))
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
        let shown = match v {
            Val::Num(n) => scalar(kind, *n, format, at),
            _ => None,
        };
        match shown {
            Some(Ok(s)) => self.extend(s.chars()),
            Some(Err(stop)) => self.undrawn(stop),
            None => self.undrawn(Unsupported::new(HOLE_KIND, at).into()),
        }
        Ok(())
    }
}
