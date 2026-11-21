//! A `say` or `dialog` as the `await` reads it (ldh-interp say.rs ▸
//! say_run): its speed, its text wrapped and paged at compile time (or
//! formatted for the ROM to wrap, dyn_says.rs), the box's rows, ▼ and a
//! `dialog`'s choice row. Split from text_waits.rs.

use ldh_ir::ast::{self, ExprKind, Layer, Origin, Speed};
use ldh_ir::lir::{DynSay, MenuWait, SayWait, TextPiece};

use crate::LowerError;
use crate::code::Lower;
use crate::text_waits::{
    BOX_COLS, CURSOR, DEFAULT_TICKS, MORE, MORE_COL, ROW_GLYPHS, Run, TEXT_COL,
};

impl Lower<'_> {
    /// A `say` (`choice` None) or `dialog`, as ldh-interp say.rs ▸
    /// say_run reads it at the `await`, and the pieces of the text it
    /// wraps at run time, if it does.
    pub(crate) fn say_wait(
        &mut self,
        o: &Origin,
        text: &ast::Expr,
        speed: Option<&Speed>,
        choice: Option<&ast::Expr>,
    ) -> Result<(SayWait, Option<Vec<TextPiece>>), LowerError> {
        let (rows, at_row) = self.message_box(o)?;
        let every = self.say_every(speed, o)?;
        // A text known only at the `await` is formatted there and wrapped
        // into pages as each starts (textwait.asm ▸ TwNextLine).
        let dynamic = self.dynamic_say(text, choice.is_some(), o)?;
        self.say_wait_rest(o, text, choice, (rows, at_row), every, dynamic)
    }

    /// A say's ticks a letter: 0 for `max` (and a count of 0 or less, as
    /// the interpreter's say.rs draws it).
    pub(crate) fn say_every(&self, speed: Option<&Speed>, o: &Origin) -> Result<u8, LowerError> {
        Ok(match speed {
            None => DEFAULT_TICKS,
            Some(Speed::Max) => 0,
            Some(Speed::Frames(e)) => {
                let n = self.constant(e, "`say … speed`", o)?;
                if n <= 0 {
                    0
                } else {
                    u8::try_from(n).map_err(|_| {
                        self.unsupported("a `say … speed` past 255 ticks a letter", o)
                    })?
                }
            }
        })
    }

    fn say_wait_rest(
        &mut self,
        o: &Origin,
        text: &ast::Expr,
        choice: Option<&ast::Expr>,
        (rows, at_row): (u8, u8),
        every: u8,
        dynamic: Option<(Vec<TextPiece>, u16)>,
    ) -> Result<(SayWait, Option<Vec<TextPiece>>), LowerError> {
        // A stored text's pages are chosen by its descriptor at the
        // `await` (stored_says.rs).
        let stored = match (&dynamic, choice) {
            (None, None) => self.stored_say(text, rows, at_row, o)?,
            _ => None,
        };
        // A stored text holds no font (text.rs ▸ declared_holes).
        if stored.is_some() && self.literals.font != 0 {
            return Err(self.unsupported("a stored text in a declared font", o));
        }
        let glyphs = match (&stored, &dynamic) {
            (None, None) => self.shown_glyphs(text, o)?,
            _ => Vec::new(),
        };
        let cells = self.m.profile().maps.width_tiles as usize
            * self.m.profile().maps.height_tiles as usize;
        if glyphs.len() > cells {
            return Err(self.unsupported(
                "a say longer than the map's cells (the interpreter stops it)",
                o,
            ));
        }
        let lines: Vec<Vec<char>> = ldh_tables::wrap(&glyphs, |_| 8, ROW_GLYPHS * 8)
            .into_iter()
            .map(|l| glyphs[l.start..l.end].to_vec())
            .collect();
        let rows_n = usize::from(rows.max(1));
        let mut pages: Vec<Vec<Vec<char>>> = lines.chunks(rows_n).map(<[_]>::to_vec).collect();
        let last_row = i64::from(at_row) + rows_n as i64 - 1;
        let mut part = 1000;
        let mut next = || {
            part += 1;
            part
        };
        let choice = match choice {
            None => None,
            Some(c) => {
                let ExprKind::Array(items) = &c.kind else {
                    return Err(self.unsupported("a dialog choice other than a list literal", o));
                };
                let mut options = Vec::with_capacity(items.len());
                for i in items {
                    options.push(self.shown_glyphs(i, o)?);
                }
                if dynamic.is_none() && pages.last().is_some_and(|p| p.len() == rows_n) {
                    pages.push(Vec::new());
                }
                Some(options)
            }
        };
        if pages.is_empty() && dynamic.is_none() {
            pages.push(Vec::new());
        }
        let blank = self.literals.index(*o, next(), vec![' '; BOX_COLS]);
        let mut row_cells = Vec::new();
        for r in 0..i64::from(rows) {
            row_cells.push(self.fixed_cell(0, i64::from(at_row) + r, o)?);
        }
        let more = self.run_lit(
            o,
            next(),
            Run {
                layer: Layer::Fixed,
                col: MORE_COL,
                row: last_row,
                glyphs: vec![MORE],
            },
        )?;
        let mut laid = Vec::with_capacity(pages.len());
        for page in pages {
            let mut ls = Vec::with_capacity(page.len());
            for (i, line) in page.into_iter().enumerate() {
                ls.push(self.run_lit(
                    o,
                    next(),
                    Run {
                        layer: Layer::Fixed,
                        col: TEXT_COL,
                        row: i64::from(at_row) + i as i64,
                        glyphs: line,
                    },
                )?);
            }
            laid.push(ls);
        }
        let choice = match choice {
            None => None,
            Some(options) => {
                // ldh-interp menu.rs ▸ MenuRun::choice: across the box's
                // last row from column 1, on the fixed layer, starting on
                // the first; its row each item's cursor cell and glyphs,
                // one blank cell between items.
                let cursor = (!options.is_empty()).then_some(0usize);
                let mut row = Vec::new();
                let mut cells = Vec::new();
                let mut col = TEXT_COL;
                for (i, item) in options.iter().enumerate() {
                    if i > 0 {
                        row.push(' ');
                    }
                    row.push(if cursor == Some(i) { CURSOR } else { ' ' });
                    row.extend_from_slice(item);
                    cells.push(self.fixed_cell(col, last_row, o)?);
                    col += item.len() as i64 + 2;
                }
                let (cell, lit) = self.run_lit(
                    o,
                    next(),
                    Run {
                        layer: Layer::Fixed,
                        col: TEXT_COL,
                        row: last_row,
                        glyphs: row,
                    },
                )?;
                let mark = self.literals.index(*o, next(), vec![CURSOR]);
                let space = self.literals.index(*o, next(), vec![' ']);
                let n = options.len();
                Some((
                    cell,
                    lit,
                    MenuWait {
                        cells,
                        enabled: vec![true; n],
                        start: cursor.map(|c| c as u8),
                        wrap: false,
                        across: true,
                        cursor: Some((mark, space)),
                        writes: Vec::new(),
                    },
                ))
            }
        };
        let (dynamic, format) = match dynamic {
            None => (None, None),
            Some((pieces, cap)) => {
                let mut lines = Vec::with_capacity(rows_n);
                for r in 0..rows_n as i64 {
                    lines.push(self.fixed_cell(TEXT_COL, i64::from(at_row) + r, o)?);
                }
                let dyn_say = DynSay {
                    owner: self.owner,
                    trail: self.cur_trail,
                    cap,
                    lines,
                    block: 0,
                    buf: 0,
                };
                (Some(Box::new(dyn_say)), Some(pieces))
            }
        };
        let say = SayWait {
            every,
            rows: row_cells,
            blank,
            more,
            pages: laid,
            choice,
            stored,
            dynamic,
        };
        Ok((say, format))
    }
}
