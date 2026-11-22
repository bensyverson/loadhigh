//! The `shade` item's pins (question 993; project/2026-11-21-dmg-shade-table.md
//! ▸ 1): one color, hex only, pinned to one of the four grays. A color
//! pinned twice after RGB555 truncation (09 ▸ Authoring forms: one color in
//! RGB555, which keeps each channel's top 5 bits) is D-SHADE-TWICE at each
//! later pin, naming the first, whatever shades they name — as gbcli
//! refuses a repeat in its `pins`, so a program refused at either layer is
//! refused at both. A shade that is not one of the four grays is judged as
//! a palette color is (palette_colors.rs): a name nothing declares is
//! D-UNKNOWN-NAME with the nearest gray, one the program declares or a
//! built-in's is D-TYPE-MISMATCH. A pinned color no image or palette uses
//! draws nothing: art changes more often than the table. A CST post-pass
//! of declarations alone, as palette_shape.rs is.

use std::collections::HashMap;

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::Parse;
use ldh_syntax::ast::ItemKind;

use crate::asset_names::declared_kind;
use crate::builtins;
use crate::nearest::closest;
use crate::palette_colors::GRAYS;
use crate::symbols::Symbols;
use crate::ty::Ty;

const GRAY_REMEDY: &str = "write white, lightgray, darkgray or black";

/// What `name` is, when the program declares it or it is a built-in's:
/// `enum`, `u32` for `ticks`, `built-in callable` for `rand`.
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

/// A color's bytes as written, `#rgb` doubling each digit; None for a
/// color the parser already refused.
fn bytes(color: &str) -> Option<[u8; 3]> {
    let digits = color.strip_prefix('#')?;
    let hex = match digits.len() {
        3 => digits.chars().flat_map(|c| [c, c]).collect(),
        6 => digits.to_owned(),
        _ => return None,
    };
    let channel = |i: usize| u8::from_str_radix(hex.get(2 * i..2 * i + 2)?, 16).ok();
    Some([channel(0)?, channel(1)?, channel(2)?])
}

/// One color's identity: RGB555, each channel's top 5 bits (09 ▸ Authoring
/// forms), the truncation a pin is judged after, so two spellings equal in
/// RGB555 are one color.
fn rgb555(color: &str) -> Option<(u8, u8, u8)> {
    bytes(color).map(|[r, g, b]| (r >> 3, g >> 3, b >> 3))
}

/// One `shade` pin as the merge rule reads it: the shade its color builds
/// as, and the pin as written, so a warning the pin decides can name it.
pub(crate) struct Pin<'a> {
    pub shade: u8,
    pub spelled: &'a str,
}

/// Each color a `shade` item pins, by RGB555, with its shade: a palette's
/// hex entry of that color builds as the pin's shade, not the project
/// rule's (ldh-assets shade_table.rs ▸ `byte_of`), so a pin decides
/// whether that entry and a gray of the same shade collide
/// W-PALETTE-COLORS-MERGE (palette_shape.rs ▸ `collision`), either way. A
/// pin whose shade is no gray is refused by `check`, so the program is not
/// built.
pub(crate) fn pinned_shades(files: &[Parse]) -> HashMap<[u8; 3], Pin<'_>> {
    let mut out = HashMap::new();
    for parse in files {
        for item in parse.file().items().filter(|i| i.kind == ItemKind::Shade) {
            let Some(pin) = item.shade_pin() else {
                continue;
            };
            let Some((color, shade)) = pin.written() else {
                continue;
            };
            let (Some((r, g, b)), Some(n)) = (
                rgb555(color),
                GRAYS.iter().position(|gray| *gray == shade.text),
            ) else {
                continue;
            };
            out.insert(
                [r, g, b],
                Pin {
                    shade: n as u8,
                    spelled: color,
                },
            );
        }
    }
    out
}

/// D-SHADE-TWICE for each pin in `files` whose color an earlier pin
/// already holds in RGB555, and D-UNKNOWN-NAME or D-TYPE-MISMATCH for each
/// shade that is no gray, as palette_colors.rs judges a color.
pub(crate) fn check(files: &[Parse], syms: &Symbols<'_>) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    // Each color's first pin, by identity: where it stands and how it was
    // spelled, so a later pin can name it.
    let mut first: HashMap<(u8, u8, u8), (u32, String)> = HashMap::new();
    for parse in files {
        for item in parse.file().items().filter(|i| i.kind == ItemKind::Shade) {
            let Some(pin) = item.shade_pin() else {
                continue;
            };
            let Some((color, shade)) = pin.written() else {
                continue;
            };
            let label = format!("shade {color}");
            let at = pin
                .color_token()
                .map_or_else(|| parse.span(0, 0), |t| parse.span(t.start, t.end()));
            if !GRAYS.contains(&shade.text) {
                let span = parse.span(shade.token.start, shade.token.end());
                let d = if let Some(got) = other_kind(syms, shade.text) {
                    Diagnostic::from_catalog(
                        Code::TypeMismatch,
                        span,
                        &[
                            ("want", "a gray"),
                            ("place", &label),
                            ("got", &got),
                            ("expr", shade.text),
                        ],
                    )
                } else {
                    let nearest = closest(shade.text, GRAYS.into_iter()).join(", ");
                    if nearest.is_empty() {
                        Diagnostic::from_catalog_also(
                            Code::UnknownName,
                            span,
                            &[("name", shade.text)],
                        )
                    } else {
                        Diagnostic::from_catalog(
                            Code::UnknownName,
                            span,
                            &[("name", shade.text), ("nearest", &nearest)],
                        )
                    }
                };
                out.push(
                    d.expect("08's templates for D-UNKNOWN-NAME and D-TYPE-MISMATCH")
                        .with_item(label.clone())
                        .with_remedy(GRAY_REMEDY),
                );
                continue;
            }
            let Some(id) = rgb555(color) else {
                continue;
            };
            match first.get(&id) {
                Some((line, spelling)) => {
                    let same = *spelling == color;
                    let args: &[(&str, &str)] = if same {
                        &[("color", color), ("line", &line.to_string())]
                    } else {
                        &[
                            ("color", color),
                            ("first", spelling),
                            ("line", &line.to_string()),
                        ]
                    };
                    let d = if same {
                        Diagnostic::from_catalog(Code::ShadeTwice, at, args)
                    } else {
                        Diagnostic::from_catalog_also(Code::ShadeTwice, at, args)
                    };
                    out.push(
                        d.expect("08's templates for D-SHADE-TWICE")
                            .with_item(label.clone()),
                    );
                }
                None => {
                    first.insert(id, (at.line, color.to_owned()));
                }
            }
        }
    }
    out
}
