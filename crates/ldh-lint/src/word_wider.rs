//! L-WORD-WIDER-THAN-BOX (08 ▸ Lint catalog; 05 ▸ Text and font ▸ Line
//! breaking): a word in a `say` too wide for the box breaks after the
//! last glyph that fits. The breaking is ldh-tables' `wrap`, the one the
//! interpreter and the compiler call, over the box's 144 px (18 glyphs
//! of 8 px, 08 Revision 194), each line of the text by itself.
//!
//! Reach: an `await say` of a literal text, anywhere in the program's own
//! code; once per word that forces a break. A template's text is not
//! judged (its holes' widths are known only when it runs), and neither is
//! a `dialog`'s prompt, which 08's row does not name. Every glyph is 8 px
//! wide, the fixed font's advance, so a text only variable fonts' boxes
//! run is not judged: the lint has no glyph widths (ldh-ir say_boxes.rs).

use ldh_diag::{Code, Diagnostic};
use ldh_ir::ast::{Expr, ExprKind, Glyph, Wait};
use ldh_ir::lir::{BOX_ROW_PX, FIXED_GLYPH_PX};

use crate::Ctx;
use crate::walk::{self, Visit};

/// A `say` box's room: 18 glyphs from column 1, at the fixed font's
/// 8 px advance (ldh-ir's one source; 05 ▸ Line breaking).
const BOX_PX: u32 = BOX_ROW_PX;
/// The fixed font's advance.
const GLYPH_PX: u32 = FIXED_GLYPH_PX;
/// A glyph named in the text (`\g{heart}`) is one glyph of no break class.
const NAMED: char = '\u{E000}';

#[derive(Default)]
struct Says<'a> {
    found: Vec<&'a Expr>,
}

impl<'a> Visit<'a> for Says<'a> {
    fn expr(&mut self, e: &'a Expr) {
        if let ExprKind::Await(w) = &e.kind
            && let Wait::Say { text, .. } = &**w
        {
            self.found.push(text);
        }
    }

    fn enter(&mut self, s: &'a ldh_ir::ast::Stmt) {
        if let ldh_ir::ast::StmtKind::Await(Wait::Say { text, .. }) = &s.kind {
            self.found.push(text);
        }
    }
}

/// The words of `text` that force a break, each as written.
fn too_wide(text: &[char]) -> Vec<String> {
    let mut out = Vec::new();
    for para in text.split(|&c| c == '\n') {
        let ops = ldh_tables::opportunities(para);
        let mut mid_word = false;
        for line in ldh_tables::wrap(para, |_| GLYPH_PX, BOX_PX) {
            // A forced line right after another starts inside the same word.
            let continues = std::mem::replace(&mut mid_word, line.forced);
            if !line.forced || continues {
                continue;
            }
            let end = ops
                .iter()
                .find(|o| o.end > line.start)
                .map_or(para.len(), |o| o.end);
            let word: String = para[line.start..end].iter().collect();
            if !out.contains(&word) {
                out.push(word);
            }
        }
    }
    out
}

pub(crate) fn check(cx: &Ctx<'_>) -> Vec<Diagnostic> {
    let mut says = Says::default();
    for u in walk::units(cx) {
        walk::unit(&u, &mut says);
    }
    let variable = ldh_ir::say_boxes::variable_only(cx.typed);
    let mut out = Vec::new();
    for e in says.found {
        let ExprKind::Text(glyphs) = &e.kind else {
            continue;
        };
        if !cx.own(e.origin) || variable.contains(&(e.origin.file.0, e.origin.span)) {
            continue;
        }
        let chars: Vec<char> = glyphs
            .0
            .iter()
            .map(|g| match g {
                Glyph::Char(c) => *c,
                Glyph::Named(_) => NAMED,
            })
            .collect();
        let line = cx.line(e.origin).to_string();
        for word in too_wide(&chars) {
            let width = (word.chars().count() as u32 * GLYPH_PX).to_string();
            out.push(cx.diag(
                Code::WordWiderThanBox,
                e.origin,
                &[
                    ("line", &line),
                    ("word", &word),
                    ("width", &width),
                    ("room", &BOX_PX.to_string()),
                ],
            ));
        }
    }
    out
}
