//! D-PALETTE-COLORS (09 ▸ Palettes): a palette names exactly 4 colors, and
//! a hex color is `#rgb` or `#rrggbb`. The lexer takes 3 to 6 hex digits
//! as one COLOR, so `#1234` and `#12345` reach the checker, which refuses
//! each at the color; another count is refused at the list. Either left
//! the palette with no colors in the typed AST, so the build failed late.
//! A color's name is palette_colors.rs's to judge, and still counts here.
//!
//! W-PALETTE-COLORS-MERGE (08): two colors of one palette that are one
//! color in RGB555 — a repeat, or two spellings that differ only below
//! each channel's top 5 bits — warn at the later color, both spellings
//! named, since what gbcli builds of them is what one color would give
//! (09 ▸ Palettes). The colors are judged by `PaletteColor` itself
//! (ldh-ir), the one definition the elaborator and ldh-assets's plan
//! read too.

use ldh_diag::{Code, Diagnostic};
use ldh_ir::ast::PaletteColor;
use ldh_syntax::ast::{ItemKind, Node};
use ldh_syntax::{Parse, TokenKind};

/// The colors a palette names.
const COUNT: usize = 4;

/// D-PALETTE-COLORS for each palette in `files` of another count than 4,
/// and for each of its hex colors of 4 or 5 digits; and
/// W-PALETTE-COLORS-MERGE for each color an earlier color of the same
/// palette already spelled in RGB555.
pub(crate) fn check(files: &[Parse]) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for parse in files {
        for item in parse.file().items().filter(|i| i.kind == ItemKind::Palette) {
            let node = Node::new(item.syntax(), item.source_text());
            let name = item.name().map_or("", |n| n.text);
            let label = format!("palette {name}");
            let mut tokens = node.tokens().skip_while(|t| t.kind != TokenKind::LParen);
            let Some(open) = tokens.next() else { continue };
            let mut colors = 0;
            // Each color as written, its span and its RGB555 where it is
            // one (a color another rule refuses parses to none and is no
            // color to compare).
            let mut spelled: Vec<(&str, [u8; 3], ldh_diag::Span)> = Vec::new();
            let mut close = None;
            for t in tokens {
                match t.kind {
                    TokenKind::Ident | TokenKind::Color => {
                        colors += 1;
                        let text = t.text(node.source);
                        match PaletteColor::parse(text) {
                            Some(c) => {
                                spelled.push((text, c.rgb555(), parse.span(t.start, t.end())))
                            }
                            None => {
                                if t.kind == TokenKind::Color && !matches!(text.len() - 1, 3 | 6) {
                                    let span = parse.span(t.start, t.end());
                                    let d = Diagnostic::from_catalog_also(
                                        Code::PaletteColors,
                                        span,
                                        &[("name", name), ("color", text)],
                                    );
                                    out.push(
                                        d.expect("08's second template").with_item(label.clone()),
                                    );
                                }
                            }
                        }
                    }
                    TokenKind::RParen => {
                        close = Some(t);
                        break;
                    }
                    _ => {}
                }
            }
            if colors != COUNT {
                let end = close.map_or(open.end(), |t| t.end());
                let span = parse.span(open.start, end);
                let n = colors.to_string();
                let d = Diagnostic::from_catalog(
                    Code::PaletteColors,
                    span,
                    &[("name", name), ("count", &n)],
                );
                out.push(d.expect("08's template").with_item(label.clone()));
            }
            out.extend(merged(name, &label, &spelled));
        }
    }
    out
}

/// W-PALETTE-COLORS-MERGE for each color in `spelled` an earlier one
/// equals in RGB555, at that color, both spellings named.
fn merged(name: &str, label: &str, spelled: &[(&str, [u8; 3], ldh_diag::Span)]) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for (i, (text, rgb, span)) in spelled.iter().enumerate() {
        let Some((first, _, _)) = spelled[..i].iter().find(|(_, e, _)| e == rgb) else {
            continue;
        };
        let d = Diagnostic::from_catalog(
            Code::PaletteColorsMerge,
            span.clone(),
            &[("palette", name), ("a", first), ("b", text)],
        );
        out.push(d.expect("08's template").with_item(label.to_owned()));
    }
    out
}
