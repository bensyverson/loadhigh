//! W-TEXT-OVERFLOWS (rulings ▸ Hundred-twenty-fourth round 1, question
//! 960; 08 Revision 1310): a template whose worst-case length passes the
//! 128 glyphs a text shows (`ldh_tables::MAX_TEXT_GLYPHS`), or one with no
//! bound, a text that feeds on itself (`t = "{t}x"` in a loop), is warned
//! of. Past 128 the ROM cuts a copied text (04 Revision 1133) and the
//! interpreter stops (`text_too_long`); both stay, and this says so first.
//!
//! A template's bound is its literal glyphs plus each hole's: a number's
//! widest decimal by its format, an enum's or a row's longest name, a
//! text's bound. A width past the most the ROM builds is no width, so the
//! hole takes its type's widest and the refused hole's width draws no
//! warning of its own (review rv225 F3). A text variable's bound is the
//! longest value assigned to it, a parameter's the longest argument passed
//! (a default left out among them), a `fn`'s result the longest value it
//! returns, a field's the longest value it is given anywhere, an element's
//! the longest of its array: a fixpoint over the program's calls and
//! assignments (solve.rs), where a cycle that grows has no bound. The bound
//! is the same wherever the code runs, so a value given in one scene bounds
//! a template in any.
//!
//! It needs each hole's type, which the elaborator decides, so it runs on
//! the elaborator's tree (design part 12 ▸ Where the checks no judge owns
//! live), over the whole program at once, as saved_tags.rs does. A std
//! module's templates are a library's and are not warned of, though the
//! texts passed to it are bounded. A `say`'s or `dialog`'s template whose
//! width is known past 128 is D-TEXT-TOO-LONG's, and the elaborator leaves
//! an error in its place (core_lang/elab/text_bounds.rs), so it is never
//! warned of twice.

mod bounds;
mod flows;
mod slots;
mod solve;

use ldh_diag::{Code, Diagnostic};
use ldh_ir::ast::{self, Expr, ExprKind, TemplatePart, Type};

use crate::program::CheckedProgram;
use bounds::{Abs, Look, UNBOUNDED, bound, hole_width};
use flows::Flows;
use slots::Ctx;

/// W-TEXT-OVERFLOWS for each template of the program's own files whose
/// bound passes the most glyphs a text shows.
pub(crate) fn check(program: &CheckedProgram<'_>, typed: &ast::Program) -> Vec<Diagnostic> {
    let files = program.files;
    let mut flows = Flows::collect(typed, files.len());
    let value = solve::solve(typed, &mut flows);
    let limit = u32::from(ldh_tables::MAX_TEXT_GLYPHS);
    let ids = &flows.ids;
    let mut look = |slot| {
        ids.get(&slot)
            .map_or(Abs::ZERO, |&id| Abs::known(value[id as usize]))
    };
    let mut out = Vec::new();
    for &(e, ctx) in &flows.templates {
        let (Some(item), ExprKind::Template(parts)) = (ctx.item, &e.kind) else {
            continue;
        };
        let Some(file) = files.get(e.origin.file.0 as usize) else {
            continue;
        };
        let max = bound(typed, e, ctx, &mut look).length();
        if max <= limit {
            continue;
        }
        let at = file.span(e.origin.span.start as usize, e.origin.span.end as usize);
        let limit = limit.to_string();
        let bounds = holes(typed, parts, ctx, &mut look);
        let d = if max == UNBOUNDED {
            let name = bounds
                .iter()
                .find(|(_, b)| *b == UNBOUNDED)
                .map_or("a hole", |(x, _)| written(files, x));
            Diagnostic::from_catalog_also(
                Code::TextOverflows,
                at,
                &[("name", name), ("limit", &limit)],
            )
        } else {
            let mut why: Vec<String> = Vec::new();
            for (x, b) in bounds {
                let one = format!("{} up to {b}", written(files, x));
                if !why.contains(&one) {
                    why.push(one);
                }
            }
            Diagnostic::from_catalog(
                Code::TextOverflows,
                at,
                &[
                    ("max", &max.to_string()),
                    ("why", &why.join(", ")),
                    ("limit", &limit),
                ],
            )
        };
        let d = d.expect("08's template, filled with its holes");
        out.push(d.with_item(flows.items[item as usize].clone()));
    }
    out
}

/// Each hole of a template, with its bound.
fn holes<'e>(
    p: &ast::Program,
    parts: &'e [TemplatePart],
    ctx: Ctx,
    look: &mut Look<'_>,
) -> Vec<(&'e Expr, u32)> {
    parts
        .iter()
        .filter_map(|part| match part {
            TemplatePart::Hole { value, format } => Some((value, format)),
            TemplatePart::Text(_) => None,
        })
        .map(|(value, format)| {
            let b = if value.ty == Type::Text {
                bound(p, value, ctx, look).length()
            } else {
                hole_width(p, &value.ty, format.as_deref())
            };
            (value, b)
        })
        .collect()
}

/// A hole's expression as written.
fn written<'f>(files: &'f [ldh_syntax::Parse], x: &Expr) -> &'f str {
    let (start, end) = (x.origin.span.start as usize, x.origin.span.end as usize);
    files
        .get(x.origin.file.0 as usize)
        .and_then(|f| f.source().get(start..end))
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("a hole")
}
