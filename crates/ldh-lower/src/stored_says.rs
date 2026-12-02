//! A `say` of a stored text (patterns.md Errata 213): its pages for every
//! descriptor the program holds, laid out once every text is lowered.

use ldh_ir::ast::{self, ExprKind, Origin};
use ldh_ir::lir::{SayWait, StoredSay, TextWaitRun};

use crate::LowerError;
use crate::code::Lower;
use crate::text_waits::{ROW_GLYPHS, TEXT_COL};

impl Lower<'_> {
    /// A `say` of a stored text in a box of `rows` rows from `at_row`:
    /// the text's address now, and each row's first text cell; None for a
    /// literal or a template.
    pub(crate) fn stored_say(
        &mut self,
        text: &ast::Expr,
        rows: u8,
        at_row: u8,
        o: &Origin,
    ) -> Result<Option<StoredSay>, LowerError> {
        if text.ty != ast::Type::Text
            || matches!(text.kind, ExprKind::Text(_) | ExprKind::Template(_))
        {
            return Ok(None);
        }
        let address = self.text_address(text)?;
        // The wait this say becomes is the next site (text_waits.rs).
        let site = self.literals.waits.len();
        let font = self.literals.font;
        self.literals.say_origins.push((site, *o, font));
        let mut lines = Vec::new();
        for r in 0..i64::from(rows) {
            lines.push(self.fixed_cell(TEXT_COL, i64::from(at_row) + r, o)?);
        }
        Ok(Some(StoredSay {
            text: address,
            latch: 0,
            lines,
            pages: Vec::new(),
        }))
    }
}

/// Each `say` of a stored text's pages for every descriptor, once every
/// text is lowered (patterns.md Errata 213): a descriptor of literal runs
/// alone wraps as a literal does, so the say shows exactly what the
/// interpreter's does. A program that stores a template with holes, or
/// whose saved set holds text (the glyphs descriptor, whose run a
/// `restore` writes), has a text no compile-time wrap knows: its says
/// wrap at the `await` instead (dyn_says.rs), so none is laid out here
/// once the lowering has found such a descriptor (text_store.rs ▸
/// `Layout::wrapped`); the pass that finds it is lowered again, and its
/// refusal below is never kept.
pub(crate) fn fill_stored_says(
    m: &crate::model::Model<'_>,
    lits: &mut crate::text::Literals,
) -> Result<(), LowerError> {
    let mut waits = std::mem::take(&mut lits.waits);
    let filled = (|| {
        for (site, w) in waits.iter_mut().enumerate() {
            let TextWaitRun::Say(SayWait {
                stored: Some(st), ..
            }) = &mut w.run
            else {
                continue;
            };
            let cells = st.lines.clone();
            // Keyed by the say's site, not its text's place: two says of
            // one text in boxes of two heights lay out their own pages
            // (review rv173 F5).
            // Its pages are numbered in its box's font.
            let (origin, font) = (lits.say_origins.iter().find(|(s, ..)| *s == site))
                .map(|&(_, o, f)| (o, f))
                .ok_or_else(|| LowerError::Internal("a stored say with no origin".into()))?;
            let mut all = vec![vec![Vec::new()]];
            for (d, desc) in lits.descs.clone().iter().enumerate() {
                let mut glyphs = Vec::new();
                for piece in desc {
                    let ldh_ir::lir::DescPiece::Lit(l) = piece else {
                        return Err(LowerError::Unsupported {
                            what: "a `say` of a stored text in a program that stores a text no compile-time wrap knows (its wrap at run time)".into(),
                            at: m.at(&origin),
                        });
                    };
                    glyphs.extend_from_slice(&lits.pieces[*l]);
                }
                let lines: Vec<Vec<char>> = ldh_tables::wrap(&glyphs, |_| 8, ROW_GLYPHS * 8)
                    .into_iter()
                    .map(|l| glyphs[l.start..l.end].to_vec())
                    .collect();
                let rows = cells.len().max(1);
                let mut laid = Vec::new();
                for (pi, page) in lines.chunks(rows).enumerate() {
                    let mut ls = Vec::new();
                    for (i, line) in page.iter().enumerate() {
                        let part = ((site as u64 + 1) << 40)
                            | ((d as u64 + 1) << 20)
                            | ((pi as u64) << 10)
                            | i as u64;
                        let outer = std::mem::replace(&mut lits.font, font);
                        ls.push((cells[i], lits.index_wide(origin, part, line.clone())));
                        lits.font = outer;
                    }
                    laid.push(ls);
                }
                if laid.is_empty() {
                    laid.push(Vec::new());
                }
                all.push(laid);
            }
            st.pages = all;
        }
        Ok(())
    })();
    lits.waits = waits;
    filled
}
