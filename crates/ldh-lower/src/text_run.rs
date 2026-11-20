//! A `text` or `center` whose column or row is known only when it runs
//! (04 §7; question 451; patterns.md Errata 282): the lowering gives K9's
//! `Text` the map's base and a [`TextRun`], and textplace.asm finds the
//! cell and keeps the interpreter's stops (ldh-interp draw.rs ▸
//! queue_text, fixed_rows_shown). Split from text.rs.

use ldh_ir::ast::{self, Origin};
use ldh_ir::lir::{Operand, TextCol, TextRun};
use ldh_tables::Scalar;

use crate::LowerError;
use crate::code::Lower;
use crate::text_box::windows;

/// A column or a row: a cell known when compiling, or an expression
/// computed when the text runs.
#[derive(Clone, Copy)]
pub(crate) enum Pos<'e> {
    Known(i64),
    Run(&'e ast::Expr),
}

/// The map the textplace.asm routine places a text on is 32 cells by 32
/// rows, as its arithmetic is.
const MAP_SIDE: u16 = 32;

impl Lower<'_> {
    /// The position `e` gives a `text`: its value when known, else the
    /// expression, which the checker types `u8`.
    pub(crate) fn position<'e>(&self, e: &'e ast::Expr, o: &Origin) -> Result<Pos<'e>, LowerError> {
        if let Some(v) = crate::fold::fold(self.m.p, e).filter(|v| v.ty().frac() == 0) {
            return Ok(Pos::Known(v.raw()));
        }
        if e.ty != ast::Type::U8 {
            return Err(self.unsupported("a `text` at a position that is not a `u8`", o));
        }
        Ok(Pos::Run(e))
    }

    /// The map's base address and the [`TextRun`] of a text at `col` (None
    /// for a `center`, which finds its column from the glyphs the pieces
    /// wrote, of the screen's `width`) and `row` of `map` (0 the
    /// background, 1 the fixed layer). The operands are lowered here, the
    /// column first.
    pub(crate) fn text_run(
        &mut self,
        o: &Origin,
        col: Option<Pos<'_>>,
        row: Pos<'_>,
        map: u8,
        width: u8,
    ) -> Result<(u16, TextRun), LowerError> {
        let maps = &self.m.profile().maps;
        let base = maps
            .cell_address(map, 0, 0)
            .filter(|_| maps.width_tiles == MAP_SIDE && maps.height_tiles == MAP_SIDE)
            .ok_or_else(|| self.unsupported("a text placed at run time on this map", o))?;
        let (first_row, rows) = if map == 1 {
            self.window_rows(o)?
        } else {
            (0, MAP_SIDE as u8)
        };
        let col = match col {
            Some(c) => TextCol::At(self.position_operand(c, o)?),
            None => TextCol::Center { width },
        };
        let row = self.position_operand(row, o)?;
        Ok((
            base,
            TextRun {
                col,
                row,
                first_row,
                rows,
            },
        ))
    }

    /// A position as an operand: an immediate when it is known (one past a
    /// byte is off the map by any reading, which the ROM then stops at).
    fn position_operand(&mut self, p: Pos<'_>, o: &Origin) -> Result<Operand, LowerError> {
        match p {
            Pos::Known(v) => match u8::try_from(v) {
                Ok(_) => Ok(Operand::Imm {
                    value: v,
                    ty: Scalar::U8,
                }),
                Err(_) => Err(self.unsupported("a `text` outside the map", o)),
            },
            Pos::Run(e) => self.expr(e),
        }
    }

    /// The first screen row the fixed layer's window shows in every scene
    /// the code runs in, and how many rows it shows from there, which are
    /// the window map's first rows: refused by name where a scene shows
    /// none, shows rows apart (a top HUD and its overlay, a bottom box
    /// beside a top HUD) or where the scenes' windows differ.
    fn window_rows(&self, o: &Origin) -> Result<(u8, u8), LowerError> {
        let windows = windows(self.m)?;
        let mut found: Option<(u8, u8)> = None;
        for s in self.run_scenes.clone().unwrap_or_default() {
            let mask = windows[s].rows;
            if mask == 0 {
                return Err(
                    self.unsupported("a fixed-layer write on a row the window does not show", o)
                );
            }
            let first = mask.trailing_zeros();
            let run = mask >> first;
            if run & run.wrapping_add(1) != 0 {
                return Err(self.unsupported(
                    "a fixed-layer `text` at a run-time position in a window of several segments",
                    o,
                ));
            }
            let at = (first as u8, run.count_ones() as u8);
            if found.is_some_and(|f| f != at) {
                return Err(self.unsupported(
                    "a fixed-layer `text` at a run-time position in code that runs in scenes whose windows differ",
                    o,
                ));
            }
            found = Some(at);
        }
        Ok(found.unwrap_or((0, MAP_SIDE as u8)))
    }
}
