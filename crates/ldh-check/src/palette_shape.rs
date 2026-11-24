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
//! gbcli's rule, and a hex entry is its `shade` pin's shade where one names
//! its color, else gbcli's answer, which the checker never sees. So the
//! check compares the shades the built byte will show where they are known:
//! a gray's shade, a pin's shade, and two entries of one RGB555, whose
//! colors any rule shades alike. Two entries whose known shades agree warn
//! at the later one, the first named; where a pin decided it, the words
//! name the pin's shade too. A hex color's shade that neither a pin nor
//! white's or black's fixed end names is gbcli's to choose, and the pair is
//! silent: a warning must not claim what the byte need not show (08
//! Revision 1364 and 1376).

use std::collections::HashMap;

use ldh_diag::{Code, Diagnostic};
use ldh_ir::ast::PaletteColor;
use ldh_syntax::ast::{ItemKind, Node};
use ldh_syntax::{Parse, TokenKind};

use crate::shade_pins::{Pin, pinned_shades};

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
fn merged<'a>(
    name: &str,
    label: &str,
    spelled: &[(PaletteColor, &str, ldh_diag::Span)],
    pins: &HashMap<[u8; 3], Pin<'a>>,
) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for (i, (color, text, span)) in spelled.iter().enumerate() {
        let Some((first, collision)) = spelled[..i]
            .iter()
            .find_map(|(earlier, first, _)| collision(*earlier, *color, pins).map(|c| (*first, c)))
        else {
            continue;
        };
        let d = match collision {
            Collision::OneColor => Diagnostic::from_catalog(
                Code::PaletteColorsMerge,
                span.clone(),
                &[("palette", name), ("a", first), ("b", text)],
            ),
            Collision::Pinned { shade, pin } => Diagnostic::from_catalog_also(
                Code::PaletteColorsMerge,
                span.clone(),
                &[
                    ("palette", name),
                    ("a", first),
                    ("b", text),
                    ("shade", &shade.to_string()),
                    ("pin", pin),
                ],
            ),
        };
        out.push(d.expect("08's templates").with_item(label.to_owned()));
    }
    out
}

/// Why two entries must build as one shade, and how the warning says it.
enum Collision<'a> {
    /// One color in RGB555, which every rule answers alike: the first
    /// wording.
    OneColor,
    /// A `shade` pin holds one entry to the other's shade: the second
    /// wording, with the pin's shade and the pin's own spelling.
    Pinned { shade: u8, pin: &'a str },
}

/// Whether `a` and `b`, two entries of one DMG palette, must build as one
/// shade (module doc): one RGB555 is one shade for two hex colors; two
/// grays of one shade are one; a gray and a hex entry are one where the
/// hex entry's known shade is the gray's.
fn collision<'a>(
    a: PaletteColor,
    b: PaletteColor,
    pins: &HashMap<[u8; 3], Pin<'a>>,
) -> Option<Collision<'a>> {
    match (a, b) {
        (PaletteColor::Rgb(_), PaletteColor::Rgb(_)) => {
            if a.rgb555() == b.rgb555() {
                return Some(Collision::OneColor);
            }
            let (shade, a_pin) = known_hex(a.rgb555(), pins)?;
            let (other, b_pin) = known_hex(b.rgb555(), pins)?;
            if shade != other {
                return None;
            }
            // Different RGB555 and one known shade: a pin named it, and the
            // later entry's pin is the one the warning stands on.
            Some(Collision::Pinned {
                shade,
                pin: b_pin.or(a_pin)?,
            })
        }
        (PaletteColor::Gray(x), PaletteColor::Gray(y)) => (x == y).then_some(Collision::OneColor),
        (PaletteColor::Gray(g), PaletteColor::Rgb(_)) => gray_hex(g, b, pins),
        (PaletteColor::Rgb(_), PaletteColor::Gray(g)) => gray_hex(g, a, pins),
    }
}

/// A gray and a hex entry: one shade where the hex entry's shade is known
/// and is the gray's. White or black spelled in hex collide with their own
/// grays whatever rule, so a pin that agrees does not change the wording;
/// any other pair needs the pin's shade, so the pin decided it.
fn gray_hex<'a>(
    g: u8,
    hex: PaletteColor,
    pins: &HashMap<[u8; 3], Pin<'a>>,
) -> Option<Collision<'a>> {
    let (shade, pin) = known_hex(hex.rgb555(), pins)?;
    if shade != g {
        return None;
    }
    if PaletteColor::Gray(g).rgb555() == hex.rgb555() && matches!(g, 0 | 3) {
        return Some(Collision::OneColor);
    }
    Some(Collision::Pinned {
        shade: g,
        pin: pin?,
    })
}

/// The shade a hex entry of `id` must build as where the checker knows it:
/// its `shade` pin's, with the pin as written, or white's or black's, which
/// every rule maps to 0 or 3. None for another unpinned hex color, whose
/// shade is gbcli's rule's.
fn known_hex<'a>(id: [u8; 3], pins: &HashMap<[u8; 3], Pin<'a>>) -> Option<(u8, Option<&'a str>)> {
    if let Some(pin) = pins.get(&id) {
        return Some((pin.shade, Some(pin.spelled)));
    }
    [0u8, 3]
        .into_iter()
        .find(|&g| PaletteColor::Gray(g).rgb555() == id)
        .map(|g| (g, None))
}
