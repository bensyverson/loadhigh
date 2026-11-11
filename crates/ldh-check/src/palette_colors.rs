//! A palette's colors (rulings ▸ Forty-sixth round 4, question 192): each
//! is one of the four grays, the shades 0 to 3 every target agrees on (04
//! ▸ The background's palette, 09 ▸ Palettes), or a hex color (`#rgb`,
//! `#rrggbb`). Any other name is D-UNKNOWN-NAME with the nearest gray, a
//! name the program declares included: a color is never a declaration.

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::ast::{ItemKind, Node};
use ldh_syntax::{Parse, TokenKind};

use crate::nearest::closest;

/// The color names a palette may write, in shade order.
const GRAYS: [&str; 4] = ["white", "lightgray", "darkgray", "black"];

const REMEDY: &str = "write white, lightgray, darkgray or black, or a hex color such as #f00";

/// D-UNKNOWN-NAME for each palette color in `files` that is no gray.
pub(crate) fn palette_colors(files: &[Parse]) -> Vec<Diagnostic> {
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
                let nearest = closest(name, GRAYS.into_iter()).join(", ");
                let d = if nearest.is_empty() {
                    Diagnostic::from_catalog_also(Code::UnknownName, span, &[("name", name)])
                } else {
                    Diagnostic::from_catalog(
                        Code::UnknownName,
                        span,
                        &[("name", name), ("nearest", &nearest)],
                    )
                };
                out.push(
                    d.expect("08's templates for D-UNKNOWN-NAME")
                        .with_item(label.clone())
                        .with_remedy(REMEDY),
                );
            }
        }
    }
    out
}
