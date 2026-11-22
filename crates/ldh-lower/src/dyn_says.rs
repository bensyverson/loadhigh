//! A `say` or `dialog` wrapped on the ROM at its `await` (question 863
//! (a); patterns.md Errata 274; ldh-gb textwait.asm ▸ TwNextLine): which
//! texts are known only then, their buffers' room in work RAM, shared by
//! the says of one trail, and where each lands. Split from text_waits.rs.

use ldh_ir::ast::{self, ExprKind, Origin, TemplatePart};
use ldh_ir::lir::{DYN_HEAD, DynSay, ScriptOwner, TextPiece, TextWait, TextWaitRun};

use crate::LowerError;
use crate::code::Lower;
use crate::text::MAX_TEXT;

/// The room a trail's says that wrap at run time share: the lines of
/// its tallest box and the glyphs of its widest text.
pub(crate) struct DynTrail {
    owner: ScriptOwner,
    trail: usize,
    rows: u16,
    cap: u16,
}

impl DynTrail {
    /// The block's head, its lines and the glyph buffer.
    pub(crate) fn bytes(&self) -> u16 {
        DYN_HEAD + 2 * self.rows + self.cap
    }

    pub(crate) fn key(&self) -> (ScriptOwner, usize) {
        (self.owner, self.trail)
    }
}

pub(crate) fn dynamic_of(w: &TextWait) -> Option<&DynSay> {
    match &w.run {
        TextWaitRun::Say(s) => s.dynamic.as_deref(),
        TextWaitRun::Menu(_) | TextWaitRun::VarSay(_) => None,
    }
}

/// Each trail with a say that wraps at run time, in the order met.
pub(crate) fn trails(waits: &[TextWait]) -> Vec<DynTrail> {
    let mut out: Vec<DynTrail> = Vec::new();
    for d in waits.iter().filter_map(dynamic_of) {
        let rows = d.lines.len() as u16;
        match out
            .iter_mut()
            .find(|t| (t.owner, t.trail) == (d.owner, d.trail))
        {
            Some(t) => {
                t.rows = t.rows.max(rows);
                t.cap = t.cap.max(d.cap);
            }
            None => out.push(DynTrail {
                owner: d.owner,
                trail: d.trail,
                rows,
                cap: d.cap,
            }),
        }
    }
    out
}

/// Each trail's block and buffer, one after another from `from`.
pub(crate) fn place_trails(trails: &[DynTrail], from: u16) -> Vec<(u16, u16)> {
    let mut at = from;
    trails
        .iter()
        .map(|t| {
            let placed = (at, at + DYN_HEAD + 2 * t.rows);
            at += t.bytes();
            placed
        })
        .collect()
}

/// Gives `say` its trail's block and buffer.
pub(crate) fn assign(
    say: &mut DynSay,
    trails: &[DynTrail],
    placed: &[(u16, u16)],
) -> Result<(), LowerError> {
    let at = trails
        .iter()
        .position(|t| (t.owner, t.trail) == (say.owner, say.trail))
        .ok_or_else(|| LowerError::Internal("a say's trail is not placed".into()))?;
    (say.block, say.buf) = placed[at];
    Ok(())
}

impl Lower<'_> {
    /// The pieces of a say's text, and its buffer's size, when the text
    /// is known only at the `await`: a template with holes, or a stored
    /// text where the program's stored texts are more than literal runs
    /// (or in a `dialog`, whose pages a stored text's descriptors do not
    /// lay out). None for a literal, or a stored text laid out at compile
    /// time (stored_says.rs).
    pub(crate) fn dynamic_say(
        &mut self,
        text: &ast::Expr,
        has_choice: bool,
        o: &Origin,
    ) -> Result<Option<(Vec<TextPiece>, u16)>, LowerError> {
        let stored = match &text.kind {
            ExprKind::Text(_) => return Ok(None),
            ExprKind::Template(parts) => {
                if !parts.iter().any(|p| matches!(p, TemplatePart::Hole { .. })) {
                    return Ok(None);
                }
                false
            }
            _ => true,
        };
        if stored && !(crate::text_store::wrapped() || has_choice) {
            return Ok(None);
        }
        let (pieces, len, _) = self.pieces(text)?;
        if len > MAX_TEXT {
            return Err(self.unsupported(
                "a say, dialog or menu text with holes of more than 128 glyphs at its widest (its buffer)",
                o,
            ));
        }
        // A stored text is cut at the room the buffer has left.
        let cap = if pieces.iter().any(|p| matches!(p, TextPiece::Stored { .. })) {
            MAX_TEXT
        } else {
            len
        };
        Ok(Some((pieces, cap)))
    }
}
