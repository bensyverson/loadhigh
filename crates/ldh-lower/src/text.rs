//! `text` and `center` to K9's `Text` (patterns.md Errata 13): a fixed-font
//! text on the background or the fixed layer (the window's map, which a
//! `hud` shows; Errata 21), one write on the write queue's visible lane
//! from its first cell's address (04 §7), each literal piece once in
//! [`Literals`] for the game font's numbering (glyphs.rs). An `if` between
//! texts branches to one `Text` each, so each knows its length and
//! `center` its column. What has no row yet is refused by name.

use std::collections::HashMap;

use ldh_ir::ast::{self, Arg, ExprKind, Glyph, Layer, Origin, TemplatePart};
use ldh_ir::lir::{Compare, Cond, Op, Operand, Term, TextPiece};
use ldh_tables::Scalar;

use crate::LowerError;
use crate::code::Lower;

/// The most glyphs one text writes: one entry of the drain's copier
/// (64 pairs of bytes, spike S3's), and what `wTextBuf` holds.
pub(crate) const MAX_TEXT: u16 = 128;

/// The glyphs a `u8` hole can show: up to three decimal digits.
const U8_DIGITS: u16 = 3;

/// The digits a `u16` hole can show.
const U16_DIGITS: u16 = 5;

/// The text literal pieces lowered so far, each once by where it is
/// written (a literal in a proc inlined twice is one piece), in the
/// order first met: [`TextPiece::Lit`] indexes them.
#[derive(Default)]
pub(crate) struct Literals {
    pub pieces: Vec<Vec<char>>,
    at: HashMap<(Origin, usize), usize>,
    /// The built-in text waits' sites (text_waits.rs), in the order met.
    pub waits: Vec<ldh_ir::lir::TextWait>,
}

impl Literals {
    pub(crate) fn index(&mut self, o: Origin, part: usize, glyphs: Vec<char>) -> usize {
        *self.at.entry((o, part)).or_insert_with(|| {
            self.pieces.push(glyphs);
            self.pieces.len() - 1
        })
    }
}

/// Where a text goes: from a cell, or centered on a background row.
#[derive(Clone, Copy)]
enum Place {
    /// `map` 0 the background, 1 the fixed layer (the window's map).
    At {
        col: i64,
        row: i64,
        map: u8,
    },
    Center {
        row: i64,
    },
}

impl Lower<'_> {
    /// `text e at (x, y)`.
    pub(crate) fn text_stmt(&mut self, o: &Origin, t: &ast::TextStmt) -> Result<(), LowerError> {
        if t.font.is_some() {
            return Err(self.unsupported("a `text … font` (declared fonts are not built)", o));
        }
        if t.speed.is_some() {
            return Err(self.unsupported("a `text … speed` (a variable font's wait)", o));
        }
        let col = self.position(&t.x, o)?;
        let row = self.position(&t.y, o)?;
        let at = |fixed: bool| Place::At {
            col,
            row,
            map: u8::from(fixed),
        };
        if let Some(l) = t.layer {
            return self.text_to(o, &t.text, at(l == Layer::Fixed));
        }
        let (fixed, of) = self.fixed_default_scenes().unwrap_or_default();
        if fixed.is_empty() || fixed.len() == of {
            return self.text_to(o, &t.text, at(!fixed.is_empty()));
        }
        // Code that runs in scenes of both defaults (a kind that a scene
        // with a `hud` and one without both hold): the running scene's,
        // by a test of the scene byte (review rv126 F2).
        let scene = self
            .statics
            .words
            .iter()
            .find(|w| w.name == "wScene")
            .map(|w| w.address)
            .ok_or_else(|| LowerError::Internal("no wScene".into()))?;
        let (to_fixed, to_back, join) = (self.new_block(o), self.new_block(o), self.new_block(o));
        for (i, &s) in fixed.iter().enumerate() {
            let next = if i + 1 < fixed.len() {
                self.new_block(o)
            } else {
                to_back
            };
            let cond = Cond::Compare {
                op: Compare::Eq,
                a: Operand::Abs {
                    address: scene,
                    ty: Scalar::U8,
                },
                b: Operand::Imm {
                    value: s as i64,
                    ty: Scalar::U8,
                },
            };
            self.finish(
                o,
                Term::If {
                    cond,
                    then: to_fixed,
                    otherwise: next,
                },
            );
            if next != to_back {
                self.enter(next);
            }
        }
        // Each branch runs only in its own scenes, which judge its write
        // (text_box.rs ▸ fixed_run: the rows a scene's fixed layer shows).
        let all = self.run_scenes.clone();
        let back: Vec<usize> = all
            .iter()
            .flatten()
            .copied()
            .filter(|s| !fixed.contains(s))
            .collect();
        for (b, on_fixed, scenes) in [(to_fixed, true, fixed), (to_back, false, back)] {
            self.enter(b);
            self.run_scenes = Some(scenes);
            let lowered = self.text_to(o, &t.text, at(on_fixed));
            self.run_scenes.clone_from(&all);
            lowered?;
            self.finish(o, Term::Goto(join));
        }
        self.enter(join);
        Ok(())
    }

    /// `center(s, row)`: a background row, from column (width − n) ÷ 2,
    /// or 0 when the text is wider (question 451).
    pub(crate) fn center_stmt(&mut self, o: &Origin, c: &ast::Call) -> Result<(), LowerError> {
        let [Arg::Value(text), Arg::Value(row)] = c.args.as_slice() else {
            return Err(self.unsupported("this `center` call", o));
        };
        let row = self.position(row, o)?;
        self.text_to(o, text, Place::Center { row })
    }

    fn position(&self, e: &ast::Expr, o: &Origin) -> Result<i64, LowerError> {
        crate::fold::fold(self.m.p, e)
            .filter(|v| v.ty().frac() == 0)
            .map(|v| v.raw())
            .ok_or_else(|| self.unsupported("a `text` at a position not known at compile time", o))
    }

    fn text_to(&mut self, o: &Origin, e: &ast::Expr, place: Place) -> Result<(), LowerError> {
        if let ExprKind::If {
            cond,
            then,
            otherwise,
        } = &e.kind
        {
            let (t, f, join) = (self.new_block(o), self.new_block(o), self.new_block(o));
            self.branch(cond, t, f)?;
            for (b, side) in [(t, then), (f, otherwise)] {
                self.enter(b);
                self.text_to(o, side, place)?;
                self.finish(o, Term::Goto(join));
            }
            self.enter(join);
            return Ok(());
        }
        let allow_tear = self.allow_tear("text", o)?;
        let (pieces, len, holes) = self.pieces(e)?;
        if len > MAX_TEXT {
            return Err(self.unsupported("a text of more than 128 glyphs (the drain's copier)", o));
        }
        let profile = self.m.profile();
        let (col, row, map) = match place {
            Place::At { col, row, map } => (col, row, map),
            Place::Center { row } => {
                if holes {
                    return Err(self.unsupported(
                        "a `center` of a text with holes (its column at run time)",
                        o,
                    ));
                }
                let width = i64::from(profile.screen.width_tiles);
                (((width - i64::from(len)) / 2).max(0), row, 0)
            }
        };
        if map == 1
            && self.fixed_moved()
            && col + i64::from(len) > i64::from(profile.maps.width_tiles)
        {
            return Err(self.unsupported(
                "a `text` on a box's row that may run past its last column",
                o,
            ));
        }
        let address = if map == 1 {
            self.fixed_run(col, row, usize::from(len), o)?
        } else {
            u16::try_from(col)
                .ok()
                .zip(u16::try_from(row).ok())
                .and_then(|(c, r)| profile.maps.cell_address(map, c, r))
                .ok_or_else(|| self.unsupported("a text outside the map", o))?
        };
        self.op(
            o,
            Op::Text {
                address,
                pieces,
                allow_tear,
            },
        );
        Ok(())
    }

    /// A text's pieces, the most glyphs they show, and whether it has
    /// holes (so a length known only at run time).
    fn pieces(&mut self, e: &ast::Expr) -> Result<(Vec<TextPiece>, u16, bool), LowerError> {
        let o = &e.origin;
        let mut out = Vec::new();
        let mut len: u16 = 0;
        let mut holes = false;
        match &e.kind {
            ExprKind::Text(g) => {
                let chars = self.chars(g, o)?;
                len = glyph_count(chars.len());
                out.push(TextPiece::Lit(self.literals.index(*o, 0, chars)));
            }
            ExprKind::Template(parts) => {
                for (i, part) in parts.iter().enumerate() {
                    match part {
                        TemplatePart::Text(g) => {
                            let chars = self.chars(g, o)?;
                            if chars.is_empty() {
                                continue;
                            }
                            len = len.saturating_add(glyph_count(chars.len()));
                            out.push(TextPiece::Lit(self.literals.index(*o, i, chars)));
                        }
                        TemplatePart::Hole { value, format } => {
                            let width = match format.as_deref() {
                                None => None,
                                Some(f)
                                    if !f.starts_with('0')
                                        && f.bytes().all(|b| b.is_ascii_digit()) =>
                                {
                                    f.parse::<u8>().ok()
                                }
                                Some(_) => None,
                            };
                            let wide =
                                matches!(value.ty, ast::Type::Scalar(Scalar::U8 | Scalar::U16));
                            if format.is_some() && (width.is_none() || !wide) {
                                return Err(self.unsupported(
                                    "a text hole with a format other than a width (`{v:N}`)",
                                    o,
                                ));
                            }
                            if width.is_some() || value.ty == ast::Type::Scalar(Scalar::U16) {
                                // Right-aligned, or a `u16`: five digits at most.
                                let w = width.unwrap_or(0);
                                holes = true;
                                len = len.saturating_add(u16::from(w).max(U16_DIGITS));
                                let mut v = self.expr(value)?;
                                if v.ty() != Scalar::U16 {
                                    v = self.widen(v, Scalar::U16, o)?;
                                }
                                out.push(TextPiece::U16 { value: v, width: w });
                                continue;
                            }
                            if value.ty != ast::Type::Scalar(Scalar::U8) {
                                let ty = match &value.ty {
                                    ast::Type::Scalar(s) => s.name(),
                                    _ => "other than u8",
                                };
                                return Err(
                                    self.unsupported(&format!("a text hole of type {ty}"), o)
                                );
                            }
                            holes = true;
                            len = len.saturating_add(U8_DIGITS);
                            let v = self.expr(value)?;
                            out.push(TextPiece::U8(v));
                        }
                    }
                }
            }
            _ => return Err(self.unsupported("a stored text (a value of type `text`)", o)),
        }
        Ok((out, len, holes))
    }

    fn chars(&self, g: &ast::Glyphs, o: &Origin) -> Result<Vec<char>, LowerError> {
        g.0.iter()
            .map(|g| match g {
                Glyph::Char(c) => Ok(*c),
                Glyph::Named(_) => Err(self.unsupported("a named glyph (`\\g{…}`)", o)),
            })
            .collect()
    }
}

fn glyph_count(n: usize) -> u16 {
    u16::try_from(n).unwrap_or(u16::MAX)
}
