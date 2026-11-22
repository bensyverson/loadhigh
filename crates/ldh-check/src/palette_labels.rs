//! D-PALETTE-LABEL (08 Revision 1385; review rv242 F2): gbcli refuses a
//! palette any of whose symbols another palette, an image or a sprite
//! sheet's copy of a palette already defines (gbcli crates/build/src/
//! images/find.rs ▸ palette_collision), and a palette's label drops the
//! `_`s between its words, so `x2` and `x_2` are one symbol, and a sprite
//! the plan sends as `palette` defines `PaletteTilesEnd`, as a palette
//! `tiles_end` does. The rule and the names are ldh-ir's (sent_names.rs),
//! the ones ldh-assets' plan sends, so the check refuses exactly what
//! gbcli would once an image is sent; gbcli checks no conversion without
//! one, and this refuses them anyway, so a first sprite added never breaks
//! a game that checked clean (08 D-PALETTE-LABEL ▸ Corrected 2026-11-22).
//! On the typed AST, which alone says which `tiles` is an `animtiles` and
//! which sprite part has a sheet of its own.
//!
//! Each palette sent under its own name is judged in declaration order
//! against the images and the palettes before it, at its name, the other
//! declaration labeled. A palette of a name gbcli refuses goes under a
//! stand-in the plan keeps clear of every symbol, and is not judged; two
//! palettes of one name are D-DECLARED-TWICE's.

use std::collections::HashSet;

use ldh_diag::{Code, Diagnostic, Span};
use ldh_ir::ast::{AssetDecl, Program, SentName, SymbolOwner, Symbols, named_palettes, sent_names};

use ldh_syntax::ast::Node;

use crate::program::CheckedProgram;

pub(crate) fn check(program: &CheckedProgram<'_>, typed: &Program) -> Vec<Diagnostic> {
    let sent = sent_names(typed);
    let images: Vec<&SentName<'_>> = sent.iter().filter(|s| s.image().is_some()).collect();
    let mut symbols = Symbols::of_images(
        images
            .iter()
            .filter_map(|s| Some((s.image()?, s.stem.as_str()))),
    );
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for p in named_palettes(typed) {
        if !seen.insert(p.name.as_str()) {
            continue;
        }
        if let Some(c) = symbols.clash(&p.name)
            && let Some(at) = name_span(program, p)
        {
            let (other, decl) = match &c.with {
                SymbolOwner::Image(i) | SymbolOwner::Frames(i) => {
                    (describe(images[*i]), Some(images[*i].decl))
                }
                SymbolOwner::Palette(n) => (format!("palette {n}"), palette(typed, n)),
                SymbolOwner::Swap(i, n) => (
                    format!("{}'s copy of palette {n}", describe(images[*i])),
                    palette(typed, n),
                ),
            };
            let mut d = match c.with {
                SymbolOwner::Frames(_) => Diagnostic::from_catalog_also(
                    Code::PaletteLabel,
                    at,
                    &[("name", &p.name), ("symbol", &c.symbol), ("sheet", &other)],
                ),
                _ => Diagnostic::from_catalog(
                    Code::PaletteLabel,
                    at,
                    &[("name", &p.name), ("symbol", &c.symbol), ("other", &other)],
                ),
            }
            .expect("08's template, filled with its holes")
            .with_item(format!("palette {}", p.name));
            if let Some(span) = decl.and_then(|o| name_span(program, o)) {
                d = d.with_label(span, format!("{other} defines {}", c.symbol));
            }
            out.push(d);
        }
        symbols.add(&p.name);
    }
    out
}

/// How a message names a sent image: `sprite hero`, or a later part's
/// sheet, `sprite hero's part hat`.
fn describe(s: &SentName<'_>) -> String {
    let base = format!("{} {}", s.decl.kind.word(), s.decl.name);
    match s.part {
        Some(part) => format!("{base}'s part {}", part.name),
        None => base,
    }
}

/// The palette declared `name`.
fn palette<'t>(typed: &'t Program, name: &str) -> Option<&'t AssetDecl> {
    named_palettes(typed).into_iter().find(|a| a.name == name)
}

/// The span of declaration `decl`'s name: the item of its name whose range
/// holds where it starts, in its file.
pub(crate) fn name_span(program: &CheckedProgram<'_>, decl: &AssetDecl) -> Option<Span> {
    let parse = program.files.get(decl.origin.file.0 as usize)?;
    let at = decl.origin.span.start as usize;
    parse.file().items().find_map(|item| {
        let name = item.name()?;
        let (start, end) = Node::new(item.syntax(), item.source_text()).range();
        (name.text == decl.name && (start..=end).contains(&at))
            .then(|| parse.span(name.token.start, name.token.end()))
    })
}
