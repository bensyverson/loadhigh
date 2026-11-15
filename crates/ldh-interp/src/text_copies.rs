//! A text copied into a stored template (rulings ▸ Ninety-third round 1,
//! question 603 (a)): a hole that names a local or a parameter takes its
//! value when the template is stored (question 597 (1) (b)), and a text's
//! value is the glyphs it shows, so every text in that value is copied as
//! the glyphs it shows then, its own holes read at the store. A stored text
//! so holds one level of template: glyph runs, its own holes, and copies
//! that are glyph runs too, never a template inside a template (`s = "{s}"`
//! in a loop nested one level a store until review rv115 F1).
//!
//! What a store copies lands in its text place's glyph buffer, which holds
//! at most as many glyphs as the hardware's map has cells (1,024 on `dmg`),
//! the most a text drawn whole can show (question 465): a store that would
//! copy more is the debug check `text_too_long`.

use ldh_ir::ast::{Glyph, Glyphs};

use crate::error::{DebugCheck, R, Unsupported};
use crate::exec::Exec;
use crate::text::{HOLE_KIND, HoleKind, Source, Text, TextPart};
use crate::text_format::{Sink, number};
use crate::trail::Env;
use crate::value::Val;

impl Exec<'_, '_> {
    /// Value `v`, a local's or a parameter's taken into a stored template,
    /// every text in it made the glyphs it shows now; `held` counts the
    /// glyphs the store has copied so far, which stop past the map's cells.
    pub(crate) fn copy_value(
        &mut self,
        v: &mut Val,
        env: &mut Env,
        at: &str,
        held: &mut usize,
    ) -> R<()> {
        match v {
            Val::Text(t) => {
                let room = self.map_cells();
                let mut out = Copied {
                    parts: Vec::new(),
                    held: *held,
                    room,
                };
                self.render_into(t, env, at, &mut Vec::new(), &mut out)?;
                if out.full() {
                    let cells = u32::try_from(room).unwrap_or(u32::MAX);
                    return Err(DebugCheck::TextTooLong { cells }.into());
                }
                *held = out.held;
                *t = Text(out.parts);
            }
            // Bounded by the type's nesting, which the checker limits.
            Val::Array(items) | Val::Ring(items) | Val::Record(items) | Val::Variant(_, items) => {
                for item in items {
                    self.copy_value(item, env, at, held)?;
                }
            }
            _ => {}
        }
        Ok(())
    }
}

/// A text being copied: the glyph runs it shows, and the holes the
/// renderer does not draw yet (an enum's name, an undrawn format), each
/// kept as the value it read at the store, to stop only where it is drawn,
/// as it did uncopied.
struct Copied {
    parts: Vec<TextPart>,
    /// The glyphs the store has copied, this text's so far included.
    held: usize,
    /// How many the store may copy.
    room: usize,
}

impl Copied {
    /// Glyphs `g`, joined to the run before them.
    fn push(&mut self, g: impl IntoIterator<Item = Glyph>) {
        let g: Vec<Glyph> = g.into_iter().collect();
        self.held += g.len();
        match self.parts.last_mut() {
            Some(TextPart::Glyphs(run)) => run.0.extend(g),
            _ => self.parts.push(TextPart::Glyphs(Glyphs(g))),
        }
    }
}

impl Sink for Copied {
    fn full(&self) -> bool {
        self.held > self.room
    }

    fn glyphs(&mut self, g: &Glyphs, _at: &str) -> R<()> {
        self.push(g.0.iter().cloned());
        Ok(())
    }

    fn value(&mut self, v: &Val, kind: HoleKind, format: Option<&str>, at: &str) -> R<()> {
        match (kind, v) {
            (HoleKind::Integer, Val::Num(n)) => {
                if let Ok(s) = number(n.raw(), format, at) {
                    self.push(s.chars().map(Glyph::Char));
                    return Ok(());
                }
            }
            // A formatted text hole, which D-HOLE-FORMAT refuses: kept, it
            // would be a template inside a template.
            (HoleKind::Text, _) => return Err(Unsupported::new(HOLE_KIND, at).into()),
            _ => {}
        }
        self.parts.push(TextPart::Hole {
            source: Source::Fixed(Box::new(v.clone())),
            kind,
            format: format.map(str::to_owned),
        });
        Ok(())
    }
}
