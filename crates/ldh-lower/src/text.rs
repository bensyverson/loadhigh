//! `text` and `center` to K9's `Text` (patterns.md Errata 13): a fixed-font
//! text on the background or the fixed layer (the window's map, which a
//! `hud` shows; Errata 21), one write on the write queue's visible lane
//! from its first cell's address (04 §7), each literal piece once in
//! [`Literals`] for the game font's numbering (glyphs.rs). An `if` between
//! texts branches to one `Text` each, so each knows its length and
//! `center` its column. What has no row yet is refused by name.

use std::collections::{BTreeSet, HashMap};

use ldh_ir::ast::{
    self, Arg, AssetData, AssetId, ExprKind, FontWidth, Layer, Origin, TemplatePart,
};
use ldh_ir::lir::{Compare, Cond, HOLE_GLYPHS, Op, Operand, Term, TextPiece};
use ldh_tables::Scalar;

use crate::LowerError;
use crate::code::Lower;
use crate::text_run::Pos;
use crate::text_store::Shape;

/// The most glyphs one text writes: one entry of the drain's copier
/// (64 pairs of bytes, spike S3's), and what `wTextBuf` holds.
pub(crate) const MAX_TEXT: u16 = ldh_tables::MAX_TEXT_GLYPHS;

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
    /// Each piece's font: 0 the game font, k the k-th declared font of
    /// [`Literals::declared`] (glyphs.rs numbers each font's glyphs apart).
    pub piece_fonts: Vec<usize>,
    /// The declared fonts drawn in other than the game font, in the order
    /// first met: font k + 1 is `declared[k]`.
    pub declared: Vec<AssetId>,
    /// The glyphs each declared font's holes show (a hole's digits and
    /// signs), which no literal holds: `extra[k]` is font k + 1's.
    pub extra: Vec<BTreeSet<char>>,
    /// The declared fonts some stored text is shown in: each holds every
    /// glyph the program's stored texts can show, and remaps them from
    /// the game font's numbers (glyphs.rs ▸ number).
    pub stored_in: BTreeSet<usize>,
    /// The font the text being lowered draws in, as a font of
    /// [`Literals::piece_fonts`].
    pub font: usize,
    at: HashMap<(Origin, u64, usize), usize>,
    /// The value a dialog's or menu's texts are picked at while one of its
    /// cases is lowered (picked_waits.rs): its index's name and value; and
    /// that case's number from 1, which keeps its literals apart.
    pub pick: Option<(ldh_ir::ast::Name, i64)>,
    pub case: usize,
    /// The `start` a menu known by it only at the `await` takes while one
    /// of its sites is lowered (picked_waits.rs).
    pub start: Option<i64>,
    /// The values a menu's `disabled` items known only at the `await`
    /// take while one of its sites is lowered, in the order the menu
    /// gives them (picked_waits.rs ▸ run_time_disabled).
    pub disabled: Option<Vec<i64>>,
    /// The built-in text waits' sites (text_waits.rs), in the order met.
    pub waits: Vec<ldh_ir::lir::TextWait>,
    /// Each site's trail and origin, `waits[i]`'s at `i`, by which the
    /// sites share their work RAM (wait_slots.rs).
    pub wait_keys: Vec<crate::wait_slots::WaitKey>,
    /// The stored texts' descriptors (text_store.rs), numbered from 1:
    /// the start values' first, then each text built in code, once by
    /// where it is written.
    pub descs: Vec<ldh_ir::lir::TextDesc>,
    pub desc_at: HashMap<Origin, usize>,
    /// Each name a hole shows (an enum member's, a row's, `true`), once a
    /// font.
    names: HashMap<(usize, Vec<char>), usize>,
    /// The staging values the statement being lowered has taken.
    pub stage: u16,
    /// Each `say` of a stored text's wait site, origin and box font
    /// (stored_says.rs ▸ fill_stored_says).
    pub say_origins: Vec<(usize, Origin, usize)>,
    /// The converted fonts the host gave the lowering, a variable font's
    /// widths read from them (var_says.rs).
    pub var_art: Vec<ldh_ir::lir::FontArt>,
    /// Each variable font a say types in, by name, and the characters its
    /// says type, glyph index i + 1 at `i` (var_says.rs).
    pub var_glyphs: Vec<(String, Vec<char>)>,
    /// The most rows a message box in a variable font has.
    pub var_rows: u8,
}

impl Literals {
    /// A name's glyphs as a literal piece in the current font, once per
    /// name and font.
    pub(crate) fn name(&mut self, glyphs: Vec<char>) -> usize {
        let key = (self.font, glyphs);
        if let Some(&i) = self.names.get(&key) {
            return i;
        }
        let i = self.push(key.1.clone(), key.0);
        self.names.insert(key, i);
        i
    }

    fn push(&mut self, glyphs: Vec<char>, font: usize) -> usize {
        self.pieces.push(glyphs);
        self.piece_fonts.push(font);
        self.pieces.len() - 1
    }

    /// The font of [`Literals::piece_fonts`] declared font `f` is,
    /// numbered when first met.
    pub(crate) fn font_of(&mut self, f: AssetId) -> usize {
        match self.declared.iter().position(|&d| d == f) {
            Some(k) => k + 1,
            None => {
                self.declared.push(f);
                self.extra.push(BTreeSet::new());
                self.declared.len()
            }
        }
    }

    /// The number of the descriptor of the text written at `o`.
    pub(crate) fn desc(
        &mut self,
        o: Origin,
        desc: ldh_ir::lir::TextDesc,
    ) -> Result<usize, LowerError> {
        if let Some(&n) = self.desc_at.get(&o) {
            return Ok(n);
        }
        crate::text_store::note_holes(&desc);
        self.descs.push(desc);
        let n = self.descs.len();
        if n > usize::from(u16::MAX) {
            return Err(LowerError::Internal("more than 65535 stored texts".into()));
        }
        self.desc_at.insert(o, n);
        Ok(n)
    }
    /// Literal piece `part` written at `o`, in the current font.
    pub(crate) fn index(&mut self, o: Origin, part: usize, glyphs: Vec<char>) -> usize {
        self.index_wide(o, part as u64, glyphs)
    }

    /// [`Literals::index`] for a `part` packed from several counters, which
    /// does not fit a `usize` where that is 32 bits (the wasm build).
    pub(crate) fn index_wide(&mut self, o: Origin, part: u64, glyphs: Vec<char>) -> usize {
        if let Some(&i) = self.at.get(&(o, part, self.case)) {
            return i;
        }
        let i = self.push(glyphs, self.font);
        self.at.insert((o, part, self.case), i);
        i
    }

    /// [`Literals::index`] in the game font: a stored text's, which holds
    /// no font.
    pub(crate) fn index_game(&mut self, o: Origin, part: usize, glyphs: Vec<char>) -> usize {
        let font = std::mem::replace(&mut self.font, 0);
        let i = self.index(o, part, glyphs);
        self.font = font;
        i
    }
}

/// Where a text goes: from a cell, or centered on a background row.
#[derive(Clone, Copy)]
enum Place<'e> {
    /// `map` 0 the background, 1 the fixed layer (the window's map).
    At {
        col: Pos<'e>,
        row: Pos<'e>,
        map: u8,
    },
    Center {
        row: Pos<'e>,
    },
}

impl Lower<'_> {
    /// `text e at (x, y)`, in its font.
    pub(crate) fn text_stmt(&mut self, o: &Origin, t: &ast::TextStmt) -> Result<(), LowerError> {
        if t.speed.is_some() {
            return Err(self.unsupported("a `text … speed` (a variable font's wait)", o));
        }
        let font = self.text_font(t.font, o)?;
        self.in_font(font, |l| l.text_in_font(o, t))
    }

    /// The font of [`Literals::piece_fonts`] a text naming `font` draws in:
    /// 0 for the game font (no font named, or the one `game { font: … }`
    /// names), else the declared fixed font's. A variable font is refused
    /// by name: its renderer is the next leaf's (Wd6vYo).
    pub(crate) fn text_font(
        &mut self,
        font: Option<AssetId>,
        o: &Origin,
    ) -> Result<usize, LowerError> {
        let Some(f) = font else {
            return Ok(0);
        };
        if self.m.p.game.as_ref().and_then(|g| g.font) == Some(f) {
            return Ok(0);
        }
        if matches!(
            self.m.p.assets[f.index()].data,
            AssetData::Font {
                width: FontWidth::Variable
            }
        ) {
            return Err(
                self.unsupported("a text in a variable font (its renderer is not built)", o)
            );
        }
        Ok(self.literals.font_of(f))
    }

    /// `f` with the literals it records in `font`.
    pub(crate) fn in_font<T>(
        &mut self,
        font: usize,
        f: impl FnOnce(&mut Self) -> Result<T, LowerError>,
    ) -> Result<T, LowerError> {
        let outer = std::mem::replace(&mut self.literals.font, font);
        let lowered = f(self);
        self.literals.font = outer;
        lowered
    }

    fn text_in_font(&mut self, o: &Origin, t: &ast::TextStmt) -> Result<(), LowerError> {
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

    fn text_to(&mut self, o: &Origin, e: &ast::Expr, place: Place<'_>) -> Result<(), LowerError> {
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
        let width = i64::from(profile.screen.width_tiles);
        let known = match place {
            Place::At {
                col: Pos::Known(col),
                row: Pos::Known(row),
                map,
            } => Some((col, row, map)),
            Place::Center {
                row: Pos::Known(row),
            } if !holes => Some((((width - i64::from(len)) / 2).max(0), row, 0)),
            _ => None,
        };
        let Some((col, row, map)) = known else {
            let (col, row, map) = match place {
                Place::At { col, row, map } => (Some(col), row, map),
                Place::Center { row } => (None, row, 0),
            };
            let width = u8::try_from(width)
                .map_err(|_| LowerError::Internal("a screen wider than 255 tiles".into()))?;
            let (address, run) = self.text_run(o, col, row, map, width)?;
            self.op(
                o,
                Op::Text {
                    address,
                    pieces,
                    allow_tear,
                    run: Some(run),
                },
            );
            return Ok(());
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
                run: None,
            },
        );
        Ok(())
    }

    /// A text's pieces, the most glyphs they show, and whether its length
    /// is known only at run time (a hole, or a stored text).
    pub(crate) fn pieces(
        &mut self,
        e: &ast::Expr,
    ) -> Result<(Vec<TextPiece>, u16, bool), LowerError> {
        let o = &e.origin;
        let mut out = Vec::new();
        let mut len: u16 = 0;
        let mut holes = false;
        match &e.kind {
            ExprKind::Text(g) => {
                let chars = self.glyph_chars(g, o)?;
                len = glyph_count(chars.len());
                out.push(TextPiece::Lit(self.literals.index(*o, 0, chars)));
            }
            ExprKind::Template(parts) => {
                for (i, part) in parts.iter().enumerate() {
                    match part {
                        TemplatePart::Text(g) => {
                            let chars = self.glyph_chars(g, o)?;
                            if chars.is_empty() {
                                continue;
                            }
                            len = len.saturating_add(glyph_count(chars.len()));
                            out.push(TextPiece::Lit(self.literals.index(*o, i, chars)));
                        }
                        TemplatePart::Hole { value, format } => {
                            let shape = self.hole_shape(value, format.as_deref(), o)?;
                            holes = true;
                            len = len.saturating_add(self.shape_width(&shape));
                            out.push(self.hole_piece(value, &shape)?);
                        }
                    }
                }
            }
            // A stored text, shown as it shows now (text_store.rs).
            _ if e.ty == ast::Type::Text => {
                holes = true;
                out.push(TextPiece::Stored {
                    address: self.text_address(e)?,
                });
            }
            _ => return Err(self.unsupported("a stored text (a value of type `text`)", o)),
        }
        if self.literals.font != 0 {
            self.declared_holes(&mut out, o)?;
        }
        Ok((out, len, holes))
    }

    /// A declared font's text's holes: the glyphs they show join its font
    /// (09 Revision 1040), and since the ROM's hole routines write the game
    /// font's numbers, the text ends in a remap into its font's. A stored
    /// text holds no font: its literal runs are the game font's numbers
    /// (Literals::index_game), so the font remaps every glyph a stored
    /// text can show too (glyphs.rs ▸ number).
    fn declared_holes(&mut self, out: &mut Vec<TextPiece>, o: &Origin) -> Result<(), LowerError> {
        let mut shows = BTreeSet::new();
        let mut stored = false;
        for piece in out.iter() {
            match piece {
                TextPiece::Stored { .. } => stored = true,
                TextPiece::U8(_) => shows.extend('0'..='9'),
                TextPiece::U16 { width, .. } => {
                    shows.extend('0'..='9');
                    if *width > 0 {
                        shows.insert(' ');
                    }
                }
                TextPiece::Fixed { .. } | TextPiece::Int { .. } => {
                    shows.extend(HOLE_GLYPHS);
                }
                TextPiece::Lit(_) | TextPiece::Name { .. } | TextPiece::Remap { .. } => {}
            }
        }
        if shows.is_empty() && !stored {
            return Ok(());
        }
        let font = self.literals.font;
        self.literals.extra[font - 1].extend(shows);
        if stored {
            self.literals.stored_in.insert(font);
        }
        let run = u8::try_from(font)
            .map_err(|_| self.unsupported("more than 255 declared fonts drawn in", o))?;
        out.push(TextPiece::Remap { run });
        Ok(())
    }

    /// The most glyphs a hole of `shape` shows at once, a stored text's
    /// none (textstore.asm keeps it within the rest's room).
    fn shape_width(&self, shape: &Shape) -> u16 {
        match shape {
            Shape::U8 => U8_DIGITS,
            Shape::U16 { width } => u16::from(*width).max(U16_DIGITS),
            Shape::Name(names) => names
                .iter()
                .map(|&n| glyph_count(self.literals.pieces[n].len()))
                .max()
                .unwrap_or(0),
            Shape::Fixed { bytes, show } => show.width(*bytes),
            Shape::Int { ty, show } => show.int_width(*ty),
            Shape::Text => 0,
        }
    }
}

fn glyph_count(n: usize) -> u16 {
    u16::try_from(n).unwrap_or(u16::MAX)
}
