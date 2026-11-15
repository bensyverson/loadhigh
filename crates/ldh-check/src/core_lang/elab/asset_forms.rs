//! What the asset pipeline and `blit` read from an asset's declaration,
//! into the typed AST (rulings ▸ Eighty-eighth round 7 (a)(b) and 14,
//! questions 520 and 541): a sprite's declared size and target sheets, a
//! picture's size in tiles, a font's width, and an `animtiles`' tileset,
//! frame lists and rate. ldh-assets reads these, never the parse. A form
//! another check refuses (a frame no tileset declares, a rate out of
//! range) leaves the declaration without data; what the typed AST cannot
//! say is a gap, never a guess.

use ldh_ir::ast::{AnimTiles, AssetData, FontWidth, Size, TargetSheet};
use ldh_syntax::ast::{Item, Node};
use ldh_syntax::{NodeKind, TokenKind};

use super::Decls;

/// A sprite's declared frame size in pixels and its target sheets
/// (`dmg "file"`, each a node of its own) in written order.
pub(super) fn sprite(node: Node<'_>, name: &str) -> Result<(Size, Vec<TargetSheet>), String> {
    let size = declared_size(node).ok_or_else(|| format!("a sprite with no size: {name}"))?;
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
    Ok((size, sheets))
}

/// `picture NAME WxH`: its size in tiles. A size of no whole tiles is a
/// gap (question 573).
pub(super) fn picture(node: Node<'_>, name: &str) -> Result<AssetData, String> {
    let px = declared_size(node).ok_or_else(|| format!("a picture with no size: {name}"))?;
    if px.width % 8 != 0 || px.height % 8 != 0 || px.width == 0 || px.height == 0 {
        return Err(format!("a picture whose size is not whole tiles: {name}"));
    }
    Ok(AssetData::Picture {
        tiles: Size {
            width: px.width / 8,
            height: px.height / 8,
        },
    })
}

/// `font NAME fixed` or `font NAME variable`.
pub(super) fn font(node: Node<'_>) -> AssetData {
    let width = if node.has_word("fixed") {
        FontWidth::Fixed
    } else {
        FontWidth::Variable
    };
    AssetData::Font { width }
}

/// `animtiles NAME (a, b) (c, d) every N`: the one tileset that declares
/// every frame, each list by its kinds' indices, and the rate. Frames no
/// one tileset declares (D-UNKNOWN-NAME, D-ANIMTILES-TILESETS) or a rate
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

/// The declaration's own `WxH`: a SIZE, or `0x16`, which lexes as hex.
fn declared_size(node: Node<'_>) -> Option<Size> {
    node.tokens()
        .filter(|t| matches!(t.kind, TokenKind::Size | TokenKind::Hex))
        .find_map(|t| {
            let (w, h) = t.text(node.source).split_once(['x', 'X'])?;
            Some(Size {
                width: w.parse().ok()?,
                height: h.parse().ok()?,
            })
        })
}

/// A string literal's text without its quotes, as written: a path needs no
/// escape.
fn unquote(s: &str) -> String {
    s.strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .unwrap_or(s)
        .to_owned()
}
