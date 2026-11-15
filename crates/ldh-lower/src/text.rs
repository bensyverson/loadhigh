//! `text` and `center` to K9's `Text` (patterns.md Errata 13): a fixed-font
//! text on the background or the fixed layer (the window's map, which a
//! `hud` shows; Errata 21), one write on the write queue's visible lane
//! from its first cell's address (04 §7), each literal piece once in
//! [`Literals`] for the game font's numbering (glyphs.rs). An `if` between
//! texts branches to one `Text` each, so each knows its length and
//! `center` its column. What has no row yet is refused by name.

use std::collections::HashMap;

use ldh_ir::ast::{self, Arg, ExprKind, Glyph, Layer, Origin, SceneSetting, TemplatePart};
use ldh_ir::lir::{Op, ScriptOwner, Term, TextPiece};
use ldh_tables::Scalar;

use crate::LowerError;
use crate::code::Lower;

/// The most glyphs one text writes: one entry of the drain's copier
/// (64 pairs of bytes, spike S3's), and what `wTextBuf` holds.
pub(crate) const MAX_TEXT: u16 = 128;

/// The glyphs a `u8` hole can show: up to three decimal digits.
const U8_DIGITS: u16 = 3;

/// The text literal pieces lowered so far, each once by where it is
/// written (a literal in a proc inlined twice is one piece), in the
/// order first met: [`TextPiece::Lit`] indexes them.
#[derive(Default)]
pub(crate) struct Literals {
    pub pieces: Vec<Vec<char>>,
    at: HashMap<(Origin, usize), usize>,
}

impl Literals {
    fn index(&mut self, o: Origin, part: usize, glyphs: Vec<char>) -> usize {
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
        let fixed = match t.layer {
            Some(l) => l == Layer::Fixed,
            None => self
                .owner_scenes()
                .iter()
                .any(|s| ast::default_text_layer(&s.settings) == Layer::Fixed),
        };
        let col = self.position(&t.x, o)?;
        let row = self.position(&t.y, o)?;
        let map = u8::from(fixed);
        self.text_to(o, &t.text, Place::At { col, row, map })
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

    /// The scenes the code being lowered can run in.
    fn owner_scenes(&self) -> Vec<&ast::SceneDecl> {
        let scenes: Vec<usize> = match self.owner {
            ScriptOwner::Scene(s) => vec![s],
            ScriptOwner::Kind(k) => {
                let mut v: Vec<usize> = self
                    .statics
                    .groups
                    .iter()
                    .filter(|g| g.kind == k)
                    .flat_map(|g| g.scenes.iter().copied())
                    .collect();
                v.sort_unstable();
                v.dedup();
                v
            }
        };
        scenes
            .into_iter()
            .map(|s| &self.m.p.scenes[self.m.scenes[s].index()])
            .collect()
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
        let scenes = self.owner_scenes();
        if scenes
            .iter()
            .any(|s| s.settings.iter().any(|x| matches!(x, SceneSetting::Map(_))))
        {
            return Err(self.unsupported("a text in a scene with a map (maps are not built)", o));
        }
        let allow_tear = scenes.first().is_some_and(|s| s.allow_tear);
        if scenes.iter().any(|s| s.allow_tear != allow_tear) {
            return Err(self.unsupported(
                "a text in a kind whose scenes differ in `allow tear` (the group's flag at run time)",
                o,
            ));
        }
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
        let address = u16::try_from(col)
            .ok()
            .zip(u16::try_from(row).ok())
            .and_then(|(c, r)| profile.maps.cell_address(map, c, r))
            .ok_or_else(|| self.unsupported("a text outside the map", o))?;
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
                            if format.is_some() {
                                return Err(self.unsupported("a text hole with a format", o));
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
