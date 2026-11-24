//! What the asset pipeline and `blit` read from an asset's declaration,
//! into the typed AST (rulings ▸ Eighty-eighth round 7 (a)(b) and 14,
//! questions 520 and 541): a sprite's declared size and target sheets, a
//! picture's size in tiles, a font's width, and an `animtiles`' tileset,
//! frame lists and rate. ldh-assets reads these, never the parse. A form
//! another check refuses (a size of no whole tiles, D-ASSET-SIZE; a frame
//! no one tileset declares, D-UNKNOWN-NAME or D-ANIMTILES-TILESET; a rate
//! out of range) leaves the declaration without data; what the typed AST
//! cannot say is a gap, never a guess.

use ldh_ir::ast::{AnimTiles, AssetData, FontWidth, PaletteColor, Size, TargetSheet};
use ldh_syntax::ast::{Item, ItemKind, Node};
use ldh_syntax::{NodeKind, Token, TokenKind};

use super::Decls;

/// A sprite's declared frame size in pixels and its target sheets
/// (`dmg "file"`, each a node of its own) in written order.
/// None where the size is refused (D-ASSET-SIZE, asset_checks.rs).
pub(super) fn sprite(
    node: Node<'_>,
    name: &str,
) -> Result<Option<(Size, Vec<TargetSheet>)>, String> {
    let (_, size) = declared_size(node).ok_or_else(|| format!("a sprite with no size: {name}"))?;
    if fitted(ItemKind::Sprite, size) != size32(size) {
        return Ok(None);
    }
    let sheets = node
        .children()
        .filter(|c| c.kind() == NodeKind::SpriteOverride)
        .filter_map(|c| {
            let mut toks = c.tokens();
            let (target, file) = (toks.next()?, toks.next()?);
            (file.kind == TokenKind::String).then(|| TargetSheet {
                target: target.text(c.source).to_owned(),
                path: unquote(file.text(c.source)),
            })
        })
        .collect();
    Ok(Some((size, sheets)))
}

/// `picture NAME WxH`: its size in tiles. A size of no whole tiles is
/// D-ASSET-SIZE's (question 573 (a)) and leaves it without data.
pub(super) fn picture(node: Node<'_>, name: &str) -> Result<AssetData, String> {
    let (_, px) = declared_size(node).ok_or_else(|| format!("a picture with no size: {name}"))?;
    Ok(picture_tiles(px).map_or(AssetData::None, |tiles| AssetData::Picture { tiles }))
}

/// A canvas's declared size in pixels, where both sides read as `u16`s;
/// whether they are sides a canvas may have is D-CANVAS-SIZE's
/// (canvas_size.rs).
pub(super) fn canvas_size(c: &ldh_syntax::ast::CanvasDecl<'_>) -> Option<Size> {
    let (w, h) = c.size()?;
    Some(Size {
        width: u16::try_from(w).ok()?,
        height: u16::try_from(h).ok()?,
    })
}

/// `canvas NAME WxH [saved]` (04 §7 ▸ Canvases): its size and `saved`,
/// or no data where a side does not read as a number.
pub(super) fn canvas(item: &Item<'_>) -> AssetData {
    let Some(c) = item.canvas() else {
        return AssetData::None;
    };
    canvas_size(&c).map_or(AssetData::None, |size| AssetData::Canvas {
        size,
        saved: c.is_saved(),
    })
}

/// Picture `node`'s size in tiles, when it declares one of whole tiles.
pub(super) fn picture_tiles_of(node: Node<'_>) -> Option<Size> {
    picture_tiles(declared_size(node)?.1)
}

/// A picture's size in tiles, when its declared size `px` is whole tiles.
fn picture_tiles(px: Size) -> Option<Size> {
    (fitted(ItemKind::Picture, px) == size32(px)).then_some(Size {
        width: px.width / 8,
        height: px.height / 8,
    })
}

/// `font NAME fixed` or `font NAME variable`: its width word, never its
/// name (review rv107 F2: `font fixed variable` is variable).
pub(super) fn font(item: &Item<'_>) -> AssetData {
    let width = match item.font_width().map(|w| w.text) {
        Some("fixed") => FontWidth::Fixed,
        _ => FontWidth::Variable,
    };
    AssetData::Font { width }
}

/// `palette NAME (c0, c1, c2, c3)`: its four colors, each a gray or a
/// hex color of 3 or 6 digits. Any other count, a color of 4 or 5 digits,
/// or a name no gray (D-UNKNOWN-NAME, palette_colors.rs) leaves it
/// without data.
pub(super) fn palette(node: Node<'_>) -> AssetData {
    let colors: Option<Vec<PaletteColor>> = node
        .tokens()
        .skip_while(|t| t.kind != TokenKind::LParen)
        .filter(|t| matches!(t.kind, TokenKind::Ident | TokenKind::Color))
        .map(|t| PaletteColor::parse(t.text(node.source)))
        .collect();
    match colors.and_then(|c| <[PaletteColor; 4]>::try_from(c).ok()) {
        Some(colors) => AssetData::Palette { colors },
        None => AssetData::None,
    }
}

/// `shade #346856 darkgray` (question 993): the pin as written — its
/// color's text (the declaration's name: no identifier spells it, so
/// nothing references the item and no name collides), its color's bytes
/// and the shade 0 to 3 its gray names. A malformed item, already the
/// parser's D-SYNTAX, or a gray no table knows (D-UNKNOWN-NAME,
/// shade_pins.rs) leaves it without data, as a bad palette color does.
pub(super) fn shade(item: &Item<'_>) -> Option<(String, [u8; 3], u8)> {
    let (color, shade) = item.shade_pin()?.written()?;
    let bytes = color_bytes(color)?;
    let shade = crate::palette_colors::GRAYS
        .iter()
        .position(|g| *g == shade.text)? as u8;
    Some((color.to_owned(), bytes, shade))
}

/// A hex color's bytes as written, `#rgb` doubling each digit; None for a
/// color of other than 3 or 6 digits.
fn color_bytes(color: &str) -> Option<[u8; 3]> {
    let digits = color.strip_prefix('#')?;
    let hex = match digits.len() {
        3 => digits.chars().flat_map(|c| [c, c]).collect(),
        6 => digits.to_owned(),
        _ => return None,
    };
    let channel = |i: usize| u8::from_str_radix(hex.get(2 * i..2 * i + 2)?, 16).ok();
    Some([channel(0)?, channel(1)?, channel(2)?])
}

/// A declaration's refused size (D-ASSET-SIZE, question 573 (a)): the
/// size token, the size as written, and the nearest allowed size at least
/// as large. None where `kind` is no picture or sprite, has no size, or
/// its size is allowed.
pub(super) fn size_fault(node: Node<'_>, kind: ItemKind) -> Option<(Token, Size, (u32, u32))> {
    let (at, size) = declared_size(node)?;
    let fix = fitted(kind, size);
    (fix != size32(size)).then_some((at, size, fix))
}

/// The nearest size at least `size` that a `kind` may declare: each side a
/// whole number of tiles, 8 at least. A sprite's frame is rows 8 or 16
/// tall, stacked (09 ▸ Metasprites), which any multiple of 8 is: Pong's
/// `sprite paddle 8x24` is a row of 16 and one of 8. Any other kind's size
/// is itself.
fn fitted(kind: ItemKind, size: Size) -> (u32, u32) {
    let up = |v: u32| v.div_ceil(8).max(1) * 8;
    let (w, h) = size32(size);
    match kind {
        ItemKind::Picture | ItemKind::Sprite => (up(w), up(h)),
        _ => (w, h),
    }
}

fn size32(s: Size) -> (u32, u32) {
    (u32::from(s.width), u32::from(s.height))
}

/// `animtiles NAME (a, b) (c, d) every N`: the one tileset that declares
/// every frame, each list by its kinds' indices, and the rate. Frames no
/// one tileset declares (D-UNKNOWN-NAME, D-ANIMTILES-TILESET) or a rate
/// out of range (counts.rs) leave it without data.
pub(super) fn animtiles(decls: &Decls<'_, '_>, item: &Item<'_>, node: Node<'_>) -> AssetData {
    let lists: Vec<Vec<&str>> = item
        .frame_lists()
        .into_iter()
        .map(|(_, names)| names.iter().map(|n| n.text).collect())
        .collect();
    let every = rate(node);
    let set = decls.syms.tilesets.iter().find_map(|set| {
        let kinds = decls.members.get(set)?;
        let index = |f: &str| {
            let i = kinds.iter().position(|k| *k == f)?;
            u16::try_from(i).ok()
        };
        let lists = lists
            .iter()
            .map(|l| l.iter().map(|f| index(f)).collect::<Option<Vec<u16>>>())
            .collect::<Option<Vec<_>>>()?;
        Some((decls.asset(set)?.0, lists))
    });
    match (set, every) {
        (Some((tileset, lists)), Some(every)) if !lists.is_empty() => {
            AssetData::AnimTiles(AnimTiles {
                tileset,
                lists,
                every,
            })
        }
        _ => AssetData::None,
    }
}

/// The integer after `every`, when a `u16` past 0.
fn rate(node: Node<'_>) -> Option<u16> {
    let mut toks = node.tokens().skip_while(|t| t.text(node.source) != "every");
    toks.next()?;
    let n = toks.next().filter(|t| t.kind == TokenKind::Int)?;
    let v = crate::expr::parse_int(n.text(node.source))?;
    u16::try_from(v).ok().filter(|v| *v > 0)
}

/// The declaration's own `WxH` and its token: a SIZE, or `0x16`, which
/// lexes as hex.
fn declared_size(node: Node<'_>) -> Option<(Token, Size)> {
    node.tokens()
        .filter(|t| matches!(t.kind, TokenKind::Size | TokenKind::Hex))
        .find_map(|t| {
            let (w, h) = t.text(node.source).split_once(['x', 'X'])?;
            let size = Size {
                width: w.parse().ok()?,
                height: h.parse().ok()?,
            };
            Some((t, size))
        })
}

/// A string literal's value: its quotes taken off and its escapes read, as
/// in any string (02 ▸ Literals; review rv107 F6).
pub(super) fn unquote(s: &str) -> String {
    let inner = s.strip_prefix('"').unwrap_or(s);
    crate::glyphs::decoded(inner.strip_suffix('"').unwrap_or(inner))
}
