//! An asset's run-time data into the typed AST (leaf JOXGM2; ldh-ir
//! `AssetData`), read from its CST: a sprite's animations (`run: [run1,
//! run2] every 8`) and a tileset's `tileprops`; a map's are asset_maps.rs's.
//! Each is read where today's checker reads the same nodes (looks.rs ▸
//! anim_frames, tiles.rs ▸ tile_props). What the typed AST cannot say is a
//! gap (program_facts.rs), never a guess. A name another check refuses (a
//! frame the sprite lacks) leaves the asset without data.

use ldh_ir::ast::{Animation, AssetData, FieldIx, TileProp};
use ldh_syntax::ast::Node;
use ldh_syntax::{NodeKind, TokenKind};

use super::Decls;

/// A sprite's animations, by `AnimIx` (name order, as
/// `stmt_forms::anim_names` gives them); a frame or rate it cannot read is
/// a gap.
pub(super) fn sprite(
    decls: &Decls<'_, '_>,
    node: Node<'_>,
    name: &str,
) -> Result<AssetData, String> {
    let names = super::stmt_forms::anim_names(decls.syms, name);
    let frames_of = decls.members.get(name);
    let mut anims: Vec<Option<Animation>> = vec![None; names.len()];
    let Some(defs) = node.child(NodeKind::Anims) else {
        return Ok(AssetData::Sprite { anims: Vec::new() });
    };
    let source = node.source;
    for def in defs.children().filter(|c| c.kind() == NodeKind::AnimDef) {
        let Some(anim) = def.words().next() else {
            continue;
        };
        let Some(ix) = names.iter().position(|n| *n == anim.text) else {
            continue;
        };
        let mut frames = Vec::new();
        for t in def
            .tokens()
            .skip_while(|t| t.kind != TokenKind::LBrack)
            .take_while(|t| t.kind != TokenKind::RBrack)
            .filter(|t| t.kind == TokenKind::Ident)
        {
            let f = t.text(source);
            // D-UNKNOWN-FRAME's (looks.rs ▸ anim_frames).
            let Some(i) = frames_of
                .and_then(|fs| fs.iter().position(|x| *x == f))
                .and_then(|i| u16::try_from(i).ok())
            else {
                return Ok(AssetData::None);
            };
            frames.push(i);
        }
        // `every` is optional in the grammar, and no part gives an unwritten
        // rate (question 435); a written one is a positive `u16`.
        let every = match def.has_word("every") {
            false => None,
            true => Some(
                def.tokens()
                    .skip_while(|t| !(t.kind == TokenKind::Ident && t.text(source) == "every"))
                    .find(|t| t.kind == TokenKind::Int)
                    .and_then(|t| crate::expr::parse_int(t.text(source)))
                    .and_then(|v| u16::try_from(v).ok())
                    .filter(|v| *v > 0)
                    .ok_or_else(|| {
                        format!(
                            "an animation rate that is no positive u16: {name}.{}",
                            anim.text
                        )
                    })?,
            ),
        };
        if anims[ix].is_none() {
            anims[ix] = Some(Animation { frames, every });
        }
    }
    let anims = anims
        .into_iter()
        .enumerate()
        .map(|(i, a)| a.ok_or_else(|| format!("an animation with no frames: {name}.{}", names[i])))
        .collect::<Result<_, _>>()?;
    Ok(AssetData::Sprite { anims })
}

/// A `tileprops` item's properties for its tileset: each `prop: [kinds]`
/// in written order, the property a field of `TileProps`.
pub(super) fn tileprops(
    decls: &Decls<'_, '_>,
    node: Node<'_>,
    set: &str,
) -> Result<Vec<TileProp>, String> {
    let fields = decls
        .syms
        .records
        .get(crate::symbols::TILE_PROPS)
        .ok_or_else(|| "no TileProps record".to_owned())?;
    let kinds = decls
        .members
        .get(set)
        .ok_or_else(|| format!("a tileprops of no tileset: {set}"))?;
    let mut out = Vec::new();
    for prop in node.node.descendants() {
        if prop.kind != NodeKind::Prop {
            continue;
        }
        let p = Node::new(prop, node.source);
        let mut words = p.words();
        let Some(pname) = words.next() else { continue };
        let ix = fields
            .iter()
            .position(|f| f.name == pname.text)
            .ok_or_else(|| format!("a tile property TileProps lacks: {}", pname.text))?;
        let mut ks = Vec::new();
        for w in words {
            let k = kinds
                .iter()
                .position(|k| *k == w.text)
                .and_then(|k| u16::try_from(k).ok())
                .ok_or_else(|| {
                    format!("a tile property's kind the tileset lacks: {set}.{}", w.text)
                })?;
            ks.push(k);
        }
        out.push(TileProp {
            prop: FieldIx(ix as u32),
            kinds: ks,
        });
    }
    Ok(out)
}
