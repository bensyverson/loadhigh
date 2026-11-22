//! D-PALETTE-NAME (08; gbcli 2efed71, 09 ▸ The pipeline): a palette's name
//! is gbcli's `[a-z][a-z0-9_]*` — lowercase letters, digits and `_`,
//! starting with a letter (leaf `ZouqXa`) — and never `dmg`, the name gbcli
//! keeps for the DMG's own grays. Where the name lowercased is such a name,
//! the fix renames the palette to it at its declaration and at each use
//! (rulings ▸ Hundred-twenty-first round 3: `Red` → `red` is fully
//! determined, the one rename that is a default fix). The rename is made
//! only where every word spelled like the palette in the game is the
//! declaration or a name that resolves to it, so a variant or a field
//! that shares the spelling is never renamed, and only where the new
//! spelling is no word of the game, so no local, parameter or member of
//! that name can capture a renamed use; else the remedy alone. The new
//! spelling must be no built-in's and no reserved word's either
//! (`builtins::spelling` and the parser's `RESERVED`): `line` is the
//! scanline and `bg` the background, and a palette of either spelling
//! takes a later read of it as itself (reviews ver217 and rv234), while
//! `song` is no name a palette may be declared with at all.
//!
//! Where the palette's name, or its lowercase, spells a built-in, the
//! ruling of 2026-11-21 (session 78, leaf `vHDTxj`, closing review rv234 F2
//! and `ofSWY5`) makes it W-PALETTE-NAME-BUILTIN instead: a warning, no
//! fix, and the name kept, since no rename is safe and the program still
//! builds (the palette is sent to gbcli under no name of its own, 09
//! Revision 1254). Whatever a later read of the spelling does is that
//! read's own diagnostic, which the warning never hides.

use ldh_diag::{Code, Diagnostic};
use ldh_ir::ast::is_palette_name;
use ldh_syntax::ast::{ItemKind, Node};
use ldh_syntax::{NodeKind, TokenKind};

use crate::program::{CheckedProgram, NodeKey, Resolution};
use crate::symbols::Def;
use crate::ty::AssetKind;

/// D-PALETTE-NAME at the name of each palette in `program` that is not a
/// palette name, and W-PALETTE-NAME-BUILTIN at each palette whose name, or
/// whose lowercase, spells a built-in.
pub(crate) fn check(program: &CheckedProgram<'_>) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for parse in program.files {
        for item in parse.file().items().filter(|i| i.kind == ItemKind::Palette) {
            let Some(name) = item.name() else { continue };
            let lower = name.text.to_lowercase();
            let span = parse.span(name.token.start, name.token.end());
            let item_text = format!("palette {}", name.text);
            if crate::builtins::spelling(&lower) {
                // A built-in's spelling, as written or lowercased: the
                // name stays and no fix is offered, since the only
                // rename is the one that plants the built-in (Ben,
                // 2026-11-21).
                out.push(
                    Diagnostic::from_catalog(
                        Code::PaletteNameBuiltin,
                        span,
                        &[("name", name.text), ("lower", &lower)],
                    )
                    .expect("08's template, filled with its holes")
                    .with_item(item_text),
                );
                continue;
            }
            if is_palette_name(name.text) {
                continue;
            }
            let mut d = Diagnostic::from_catalog(
                Code::PaletteName,
                span,
                &[("name", name.text), ("suggested", &lower)],
            )
            .expect("08's template, filled with its holes")
            .with_item(item_text);
            if !is_palette_name(&lower) {
                d = d.with_remedy(if lower == "dmg" {
                    "rename it: dmg names the DMG's own grays".to_owned()
                } else if !lower.starts_with(|c: char| c.is_ascii_lowercase()) {
                    // gbcli's first character is a letter (leaf `ZouqXa`).
                    "rename it to start with a letter, then lowercase letters, digits and _"
                        .to_owned()
                } else {
                    "rename it with lowercase letters, digits and _".to_owned()
                });
            } else if ldh_syntax::is_reserved(&lower) {
                // `palette song` is D-RESERVED-NAME, so the rename would
                // introduce a refusal: no fix, and a remedy that says why.
                d = d.with_remedy(format!("rename it: {lower} is a reserved word"));
            } else if let Some(sites) = uses(program, name.text, &lower) {
                d = renamed(d, program, &sites, name.text, &lower);
            }
            out.push(d);
        }
    }
    out
}

/// Every word in `program` spelled `name`, as (file, start), where each is
/// the palette's declared name or a name resolving to the palette, and no
/// string holds the spelling (a template's hole is no word); None where
/// any other word or string does, or any word is spelled `new`.
fn uses(program: &CheckedProgram<'_>, name: &str, new: &str) -> Option<Vec<(usize, usize)>> {
    let palette = Resolution::Item(Def::Asset(AssetKind::Palette));
    let mut sites = Vec::new();
    for (file, parse) in program.files.iter().enumerate() {
        let src = parse.source();
        let mut words = Vec::new();
        for t in parse.root().tokens() {
            let text = t.text(src);
            match t.kind {
                TokenKind::Ident if text == name => words.push(t.start),
                // A word already spelled `new` (a local, a parameter, a
                // member) could capture a renamed use: no fix.
                TokenKind::Ident if text == new => return None,
                TokenKind::String | TokenKind::StringText | TokenKind::RawString
                    if text.contains(name) =>
                {
                    return None;
                }
                _ => {}
            }
        }
        let mut known = Vec::new();
        let mut stack = vec![Node::new(parse.root(), src)];
        while let Some(n) = stack.pop() {
            match n.kind() {
                NodeKind::Palette => {
                    if let Some(w) = n.words().nth(1).filter(|w| w.text == name) {
                        known.push(w.token.start);
                    }
                }
                NodeKind::NameRef
                    if n.text().trim() == name
                        && program.resolutions.get(&NodeKey::of(file, n)) == Some(&palette) =>
                {
                    known.push(n.range().0 + (n.text().len() - n.text().trim_start().len()));
                }
                _ => {}
            }
            stack.extend(n.children());
        }
        known.sort_unstable();
        known.dedup();
        words.sort_unstable();
        if known != words {
            return None;
        }
        sites.extend(words.into_iter().map(|w| (file, w)));
    }
    Some(sites)
}

/// `d` with the fix renaming each of `sites` from `old` to `new`.
fn renamed(
    d: Diagnostic,
    program: &CheckedProgram<'_>,
    sites: &[(usize, usize)],
    old: &str,
    new: &str,
) -> Diagnostic {
    let mut out = d.clone();
    for &(file, at) in sites {
        let span = program.files[file].span(at, at + old.len());
        match out.with_fix(span, old, new) {
            Ok(with) => out = with,
            Err(_) => return d,
        }
    }
    out
}
