//! A `say` in a message box declared in a variable font (ldh-interp
//! say.rs, vartype.rs; 05 ▸ Variable fonts): the text wrapped by its
//! glyphs' widths at 144 px and paged at compile time, as the interpreter
//! wraps it at the `await`, each letter an index into the font's glyph
//! table, which ldh-gb textvar.asm draws into the box's owned tiles. The
//! text must be known at compile time (a literal, a template of literal
//! pieces, or a picked one); a text wrapped at run time, a stored one and
//! a dialog's choice are refused by name.

use std::collections::HashMap;

use ldh_ir::ast::{self, AssetData, AssetId, ExprKind, FontWidth, Origin, Speed, TemplatePart};
use ldh_ir::lir::{self, FontArt, OwnedTiles, VarGlyphs, VarSayWait};

use crate::LowerError;
use crate::code::Lower;
use crate::text::Literals;
use crate::text_waits::{BOX_COLS, MORE, ROW_GLYPHS};

impl Lower<'_> {
    /// The variable font of the message box the code's scenes declare, if
    /// it is one.
    pub(crate) fn var_box(&self, o: &Origin) -> Result<Option<AssetId>, LowerError> {
        Ok(self.box_font_id(o)?.filter(|f| {
            matches!(
                self.m.p.assets[f.index()].data,
                AssetData::Font {
                    width: FontWidth::Variable
                }
            )
        }))
    }

    /// A `say` (or a `dialog` with no choice) in `font`'s box.
    pub(crate) fn var_say_wait(
        &mut self,
        o: &Origin,
        font: AssetId,
        text: &ast::Expr,
        speed: Option<&Speed>,
    ) -> Result<VarSayWait, LowerError> {
        let (rows, at_row) = self.message_box(o)?;
        let every = self.say_every(speed, o)?;
        if let ExprKind::Template(parts) = &text.kind
            && parts.iter().any(|p| matches!(p, TemplatePart::Hole { .. }))
        {
            return Err(self.unsupported(
                "a say in a variable font of a template with holes (its wrap at run time is not built)",
                o,
            ));
        }
        let glyphs = self.shown_glyphs(text, o)?;
        if glyphs.len() > usize::from(ldh_tables::MAX_TEXT_GLYPHS) {
            return Err(self.unsupported(
                "a say in a variable font of more than 128 glyphs (the interpreter stops it)",
                o,
            ));
        }
        let name = self.m.p.assets[font.index()].name.clone();
        let widths = widths(&self.literals.var_art, &name);
        let width = |c: char| u32::from(widths.get(&c).copied().unwrap_or(0));
        // The wrap reads a glyph's true width and the table clamps to a tile,
        // so a wider one would break lines the ROM draws differently.
        if let Some(c) = glyphs.iter().chain([&MORE]).find(|c| width(**c) > 8) {
            return Err(self.unsupported(
                &format!("a say in a variable font typing {c:?}, a glyph wider than 8 px"),
                o,
            ));
        }
        let lines: Vec<Vec<char>> = ldh_tables::wrap(&glyphs, width, ROW_GLYPHS * 8)
            .into_iter()
            .map(|l| glyphs[l.start..l.end].to_vec())
            .collect();
        let rows_n = usize::from(rows.max(1));
        let mut pages = Vec::new();
        for page in lines.chunks(rows_n) {
            let mut ls = Vec::with_capacity(page.len());
            for line in page {
                let mut letters = Vec::with_capacity(line.len());
                for &c in line {
                    letters.push(self.var_letter(&name, c, o)?);
                }
                ls.push(letters);
            }
            pages.push(ls);
        }
        if pages.is_empty() {
            pages.push(Vec::new());
        }
        let more = self.var_letter(&name, MORE, o)?;
        let mut row_cells = Vec::with_capacity(usize::from(rows));
        for r in 0..i64::from(rows) {
            row_cells.push(self.fixed_cell(0, i64::from(at_row) + r, o)?);
        }
        self.literals.var_rows = self.literals.var_rows.max(rows.max(1));
        let font = (self.literals.var_glyphs.iter())
            .position(|(n, _)| *n == name)
            .expect("var_letter registered the font");
        Ok(VarSayWait {
            every,
            rows: row_cells,
            font,
            pages,
            more,
        })
    }

    /// `c`'s glyph index in variable font `name`'s table, from 1.
    fn var_letter(&mut self, name: &str, c: char, o: &Origin) -> Result<u8, LowerError> {
        let fonts = &mut self.literals.var_glyphs;
        let f = match fonts.iter().position(|(n, _)| n == name) {
            Some(f) => f,
            None => {
                fonts.push((name.to_owned(), Vec::new()));
                fonts.len() - 1
            }
        };
        let chars = &mut fonts[f].1;
        let i = match chars.iter().position(|&g| g == c) {
            Some(i) => i,
            None => {
                chars.push(c);
                chars.len() - 1
            }
        };
        u8::try_from(i + 1).map_err(|_| {
            self.unsupported(
                "more than 255 characters typed in one variable font (a glyph index past a byte)",
                o,
            )
        })
    }
}

/// Variable font `name`'s widths by character, as the host converted it
/// (none when it gave no art: a lowering before the art is converted).
fn widths(art: &[FontArt], name: &str) -> HashMap<char, u8> {
    glyphs(art, name)
        .into_iter()
        .map(|(c, (w, _))| (c, w))
        .collect()
}

/// Each one-character glyph of `name`: its width and rows (ldh-interp
/// vartype.rs ▸ VarFont::of).
fn glyphs(art: &[FontArt], name: &str) -> HashMap<char, (u8, [u8; 8])> {
    let Some(f) = art.iter().find(|f| f.name == name) else {
        return HashMap::new();
    };
    f.glyphs
        .iter()
        .filter_map(|g| {
            let mut chars = g.key.chars();
            let c = chars.next()?;
            chars.next().is_none().then_some((c, (g.width, g.rows)))
        })
        .collect()
}

/// The variable fonts' glyph tables and the owned tiles, placed right
/// after the `glyphs` glyph tiles; nothing when no say types in one.
pub(crate) fn owned(
    literals: &Literals,
    glyphs: usize,
) -> Result<(Vec<VarGlyphs>, Option<OwnedTiles>), LowerError> {
    if literals.var_glyphs.is_empty() {
        return Ok((Vec::new(), None));
    }
    let tables = (literals.var_glyphs.iter())
        .map(|(name, chars)| {
            let art = self::glyphs(&literals.var_art, name);
            let glyphs = chars
                .iter()
                .map(|&c| {
                    let (w, rows) = art.get(&c).copied().unwrap_or((0, [0; 8]));
                    // gbcli converts a glyph of 1 to 8 px, so the wrap's width and the
                    // table's agree; a host handing wider art would diverge silently.
                    debug_assert!(w <= 8, "variable font glyph {c:?} is {w} px wide");
                    let w = w.min(8);
                    let mask = (0xFF00u16 >> w) as u8;
                    (c, w, rows.map(|r| r & mask))
                })
                .collect();
            VarGlyphs {
                name: name.clone(),
                glyphs,
            }
        })
        .collect();
    let first = usize::from(lir::FIRST_GLYPH) + glyphs;
    let len = BOX_COLS * usize::from(literals.var_rows.max(1));
    if first + len > 256 {
        return Err(LowerError::Unsupported {
            what: format!(
                "a message box in a variable font whose {len} owned tiles, after {glyphs} glyphs, pass tile 255"
            ),
            at: String::new(),
        });
    }
    let owned = OwnedTiles {
        first: first as u16,
        len: len as u16,
    };
    Ok((tables, Some(owned)))
}
