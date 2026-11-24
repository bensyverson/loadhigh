//! A palette's colors (rulings ▸ Forty-sixth round 4, question 192): each
//! is one of the four grays, the shades 0 to 3 every target agrees on (04
//! ▸ The background's palette, 09 ▸ Palettes), or a hex color (`#rgb`,
//! `#rrggbb`). Any other name is refused: a color is never a declaration.
//! A name the program does not declare is D-UNKNOWN-NAME with the nearest
//! gray; one it declares is D-TYPE-MISMATCH against a color, naming what it
//! is (`expected a color in palette q, found palette (p)`), after the
//! pattern question 191 set for a sound's name (asset_names.rs), since
//! saying it is not declared would be false (review rv20 F6); so is a
//! built-in's name, `rand` or `ticks` (review rv23 F6).

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::ast::{ItemKind, Node};
use ldh_syntax::{Parse, TokenKind};

use crate::asset_names::declared_kind;
use crate::builtins;
use crate::nearest::closest;
use crate::symbols::Symbols;
use crate::ty::Ty;

/// The color names a palette may write, in shade order: the one definition
/// in ldh-ir, which the typed AST's printer and `ldh build`'s shade listing
/// read too.
pub(crate) use ldh_ir::ast::GRAY_NAMES as GRAYS;

const REMEDY: &str = "write white, lightgray, darkgray or black, or a hex color such as #f00";

/// What `name` is, when the program declares it or it is a built-in's:
/// `palette`, `u32` for `ticks`, `built-in callable` for `rand`.
fn other_kind(syms: &Symbols<'_>, name: &str) -> Option<String> {
    if syms.def(name).is_some() {
        return Some(declared_kind(syms, name).unwrap_or_else(|| "a declaration".into()));
    }
    if let Some(t) = builtins::value(name) {
        return Some(match t {
            Ty::Unknown => "built-in value".into(),
            t => t.to_string(),
        });
    }
    builtins::CALLABLES
        .contains(&name)
        .then(|| "built-in callable".into())
}

/// D-UNKNOWN-NAME or D-TYPE-MISMATCH for each palette color in `files`
/// that is no gray, by whether `syms` declares it or it is a built-in's.
pub(crate) fn palette_colors(files: &[Parse], syms: &Symbols<'_>) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for parse in files {
        for item in parse.file().items().filter(|i| i.kind == ItemKind::Palette) {
            let node = Node::new(item.syntax(), item.source_text());
            let label = format!("palette {}", item.name().map_or("", |n| n.text));
            let colors = node
                .tokens()
                .skip_while(|t| t.kind != TokenKind::LParen)
                .filter(|t| t.kind == TokenKind::Ident);
            for t in colors {
                let name = t.text(node.source);
                if GRAYS.contains(&name) {
                    continue;
                }
                let span = parse.span(t.start, t.end());
                let d = if let Some(got) = other_kind(syms, name) {
                    Diagnostic::from_catalog(
                        Code::TypeMismatch,
                        span,
                        &[
                            ("want", "a color"),
                            ("place", &label),
                            ("got", &got),
                            ("expr", name),
                        ],
                    )
                } else {
                    let nearest = closest(name, GRAYS.into_iter()).join(", ");
                    if nearest.is_empty() {
                        Diagnostic::from_catalog_also(Code::UnknownName, span, &[("name", name)])
                    } else {
                        Diagnostic::from_catalog(
                            Code::UnknownName,
                            span,
                            &[("name", name), ("nearest", &nearest)],
                        )
                    }
                };
                out.push(
                    d.expect("08's templates for D-UNKNOWN-NAME and D-TYPE-MISMATCH")
                        .with_item(label.clone())
                        .with_remedy(REMEDY),
                );
            }
        }
    }
    out
}
