//! D-PALETTE-COLORS (09 ▸ Palettes): a palette names exactly 4 colors, and
//! a hex color is `#rgb` or `#rrggbb`. The lexer takes 3 to 6 hex digits
//! as one COLOR, so `#1234` and `#12345` reach the checker, which refuses
//! each at the color; another count is refused at the list. Either left
//! the palette with no colors in the typed AST, so the build failed late.
//! A color's name is palette_colors.rs's to judge, and still counts here.
//!
//! W-PALETTE-COLORS-MERGE (08): two colors of one palette that must build
//! as one shade warn at the later color, both spellings named, since what
//! gbcli builds of them is what one color would give (09 ▸ Palettes). The
//! colors are judged by `PaletteColor` itself (ldh-ir), the one definition
//! the elaborator and ldh-assets's plan read too.
//!
//! A DMG palette's entries are shades, not colors (ldh-assets
//! shade_table.rs ▸ `byte_of`): a gray entry is its named shade whatever
//! gbcli's rule, and a hex entry takes the project's rule, which the
//! checker never sees — gbcli chooses it at the build from the art. So a
//! collision in RGB555 is one shade only where every rule must agree on
//! it: two hex colors with one RGB555 take one rule's one answer, the same
//! gray twice is one shade, and a gray beside a hex spelling of its color
//! is one shade where the gray's shade is fixed under every rule, white
//! (0) and black (3), and no `shade` pin moves the spelling. Anything else
//! is silent, even two colors this build happens to draw alike: the
//! checker cannot know the rule, and a warning must not claim what the
//! byte need not show (review rv225 F5).

use std::collections::HashMap;

use ldh_diag::{Code, Diagnostic};
use ldh_ir::ast::PaletteColor;
use ldh_syntax::ast::{ItemKind, Node};
use ldh_syntax::{Parse, TokenKind};

use crate::shade_pins::pinned_shades;

/// The colors a palette names.
const COUNT: usize = 4;

/// D-PALETTE-COLORS for each palette in `files` of another count than 4,
/// and for each of its hex colors of 4 or 5 digits; and
/// W-PALETTE-COLORS-MERGE for each color an earlier color of the same
/// palette must build as one shade with.
pub(crate) fn check(files: &[Parse]) -> Vec<Diagnostic> {
    let pins = pinned_shades(files);
    let mut out = Vec::new();
    for parse in files {
        for item in parse.file().items().filter(|i| i.kind == ItemKind::Palette) {
            let node = Node::new(item.syntax(), item.source_text());
            let name = item.name().map_or("", |n| n.text);
            let label = format!("palette {name}");
            let mut tokens = node.tokens().skip_while(|t| t.kind != TokenKind::LParen);
            let Some(open) = tokens.next() else { continue };
            let mut colors = 0;
            // Each color as written and its span, where it is one (a color
            // another rule refuses parses to none and is no color to
            // compare).
            let mut spelled: Vec<(PaletteColor, &str, ldh_diag::Span)> = Vec::new();
            let mut close = None;
            for t in tokens {
                match t.kind {
                    TokenKind::Ident | TokenKind::Color => {
                        colors += 1;
                        let text = t.text(node.source);
                        match PaletteColor::parse(text) {
                            Some(c) => spelled.push((c, text, parse.span(t.start, t.end()))),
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
            out.extend(merged(name, &label, &spelled, &pins));
        }
    }
    out
}

/// W-PALETTE-COLORS-MERGE for each color in `spelled` an earlier one must
/// build as one shade with, at that color, both spellings named.
fn merged(
    name: &str,
    label: &str,
    spelled: &[(PaletteColor, &str, ldh_diag::Span)],
    pins: &HashMap<[u8; 3], u8>,
) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for (i, (color, text, span)) in spelled.iter().enumerate() {
        let Some((_, first, _)) = spelled[..i]
            .iter()
            .find(|(earlier, _, _)| one_shade(*earlier, *color, pins))
        else {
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

/// Whether `a` and `b`, two entries of one DMG palette, must build as one
/// shade under every rule gbcli may choose — the only collision the
/// warning can know (module doc).
fn one_shade(a: PaletteColor, b: PaletteColor, pins: &HashMap<[u8; 3], u8>) -> bool {
    match (a, b) {
        (PaletteColor::Rgb(_), PaletteColor::Rgb(_)) => a.rgb555() == b.rgb555(),
        (PaletteColor::Gray(x), PaletteColor::Gray(y)) => x == y,
        (PaletteColor::Gray(g), PaletteColor::Rgb(rgb))
        | (PaletteColor::Rgb(rgb), PaletteColor::Gray(g)) => fixed_gray(g, rgb, pins),
    }
}

/// A gray and a hex spelling of its color, where the gray's shade is white
/// or black: no rule gbcli applies to an ldh project moves either — known
/// maps them to the ends of its four, stretched puts white at 0 and black
/// at 3 by lightness, and nearest at the ends of the scale — so the pair
/// builds as one shade unless a `shade` pin moves the spelling (a palette
/// gray is its shade whatever gbcli answered for its color).
fn fixed_gray(g: u8, rgb: [u8; 3], pins: &HashMap<[u8; 3], u8>) -> bool {
    let (gray, hex) = (PaletteColor::Gray(g), PaletteColor::Rgb(rgb));
    matches!(g, 0 | 3)
        && gray.rgb555() == hex.rgb555()
        && pins.get(&hex.rgb555()).is_none_or(|&shade| shade == g)
}
