//! D-PALETTE-NAME (08; gbcli 2efed71, 09 ▸ The pipeline): a palette's name
//! is lowercase letters, digits and `_`, and never `dmg`, the name gbcli
//! keeps for the DMG's own grays. Where the name lowercased is such a name,
//! the fix renames the palette to it at its declaration and at each use
//! (rulings ▸ Hundred-twenty-first round 3: `Red` → `red` is fully
//! determined, the one rename that is a default fix). The rename is made
//! only where every word spelled like the palette in the game is the
//! declaration or a name that resolves to it, so a variant or a field
//! that shares the spelling is never renamed, and only where the new
//! spelling is no word of the game, so no local, parameter or member of
//! that name can capture a renamed use; else the remedy alone. The new
//! spelling must be no built-in's either (`builtins::GLOBAL_GUARDED`, the
//! list D-SHADOWS-BUILTIN reads): `line` is the scanline, and a palette of
//! that name would take a later `line` read in a raster band as itself
//! (review ver217's finding), so the remedy alone there too.

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::ast::{ItemKind, Node};
use ldh_syntax::{NodeKind, TokenKind};

use crate::program::{CheckedProgram, NodeKey, Resolution};
use crate::symbols::Def;
use crate::ty::AssetKind;

/// D-PALETTE-NAME at the name of each palette in `program` that is not a
/// palette name.
pub(crate) fn check(program: &CheckedProgram<'_>) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for parse in program.files {
        for item in parse.file().items().filter(|i| i.kind == ItemKind::Palette) {
            let Some(name) = item.name() else { continue };
            if valid(name.text) {
                continue;
            }
            let lower = name.text.to_lowercase();
            let span = parse.span(name.token.start, name.token.end());
            let mut d = Diagnostic::from_catalog(
                Code::PaletteName,
                span,
                &[("name", name.text), ("suggested", &lower)],
            )
            .expect("08's template, filled with its holes")
            .with_item(format!("palette {}", name.text));
            if !valid(&lower) {
                d = d.with_remedy(if lower == "dmg" {
                    "rename it: dmg names the DMG's own grays".to_owned()
                } else {
                    "rename it with lowercase letters, digits and _".to_owned()
                });
            } else if crate::builtins::GLOBAL_GUARDED.contains(&lower.as_str()) {
                // A built-in's spelling would take a later read of it as
                // the palette: `line`, the scanline, in a raster band
                // (review ver217). No fix; the remedy names another name.
                d = d.with_remedy(format!(
                    "rename it to a name that is no built-in: {lower} is one"
                ));
            } else if let Some(sites) = uses(program, name.text, &lower) {
                d = renamed(d, program, &sites, name.text, &lower);
            }
            out.push(d);
        }
    }
    out
}

/// Whether `name` is a palette name.
fn valid(name: &str) -> bool {
    !name.is_empty()
        && name != "dmg"
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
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
