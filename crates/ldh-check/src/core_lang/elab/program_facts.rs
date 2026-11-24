//! The declarations' facts read from the CST that no expression carries
//! (design part 12 ▸ The typed AST 7, and its open list of declarations
//! the part leaves out): `start`, an `rng`'s seed, a pool's `recycle`, an
//! asset's file and a sprite's frame count, a kind's hitbox, the tile
//! properties, and the manifest `game` (game_decl.rs). A fact the typed
//! AST cannot say is a gap: a checker defect, so no typed AST is given
//! with it (review rv47 F2).

use std::collections::HashMap;

use ldh_ir::ast::{
    AssetDecl, CstKind, FileId, Hidden, Hitbox, Link, Origin, Program, SceneId, Size, Span,
};
use ldh_syntax::Parse;
use ldh_syntax::TokenKind;
use ldh_syntax::ast::{Item, ItemKind, Node};

use super::Decls;

/// A declaration part the typed AST cannot say, and where.
pub(super) type Gap = (Origin, String);

/// Fills `prog`'s facts from `files`, giving each gap.
pub(super) fn fill(files: &[Parse], decls: &Decls<'_, '_>, prog: &mut Program) -> Vec<Gap> {
    let mut gaps = Vec::new();
    let folded = crate::const_values::index(files);
    let index = Index::of(prog);
    for (fi, f) in files.iter().enumerate() {
        for item in f.file().items() {
            let node = Node::new(item.syntax(), item.source_text());
            let (start, end) = node.range();
            let origin = Origin::hidden(
                FileId(fi as u32),
                Span {
                    start: start as u32,
                    end: end as u32,
                },
                Hidden::Implied,
            );
            let name = item.name().map_or("", |n| n.text);
            if item.kind == ItemKind::Game {
                let at = Origin {
                    link: Link::Cst(CstKind(node.kind() as u16)),
                    ..origin
                };
                if let Some(what) = super::game_decl::game(decls, &item, at, name, prog) {
                    gaps.push((origin, what));
                }
                continue;
            }
            if let Some(what) = fact((decls, &folded, &index), &item, node, name, origin, prog) {
                gaps.push((origin, what));
            }
        }
    }
    if let Some(props) = decls.syms.records.get(crate::symbols::TILE_PROPS) {
        prog.tile_props = props.iter().map(|p| p.name.to_owned()).collect();
    }
    gaps
}

/// Where each rng, pool, kind and asset stands in its list of `prog`, by
/// name: a scan of the list per item made a program of n actors cost n²
/// (review rv48).
struct Index {
    rngs: HashMap<String, usize>,
    pools: HashMap<String, usize>,
    kinds: HashMap<String, usize>,
    assets: HashMap<String, usize>,
}

impl Index {
    fn of(prog: &Program) -> Self {
        fn by_name<'x>(names: impl Iterator<Item = &'x String>) -> HashMap<String, usize> {
            names.enumerate().map(|(i, n)| (n.clone(), i)).collect()
        }
        Index {
            rngs: by_name(prog.rngs.iter().map(|r| &r.name)),
            pools: by_name(prog.pools.iter().map(|p| &p.name)),
            kinds: by_name(prog.kinds.iter().map(|k| &k.name)),
            assets: by_name(prog.assets.iter().map(|a| &a.name)),
        }
    }
}

/// The entry of `list` named `name`, by `index`.
fn named<'x, T>(
    list: &'x mut [T],
    index: &HashMap<String, usize>,
    name: &str,
) -> Option<&'x mut T> {
    list.get_mut(*index.get(name)?)
}

/// Fills the facts of `item`, named `name`, at `origin`; the gap, if one.
fn fact(
    (decls, folded, index): (
        &Decls<'_, '_>,
        &crate::const_values::ConstValues<'_>,
        &Index,
    ),
    item: &Item<'_>,
    node: Node<'_>,
    name: &str,
    origin: Origin,
    prog: &mut Program,
) -> Option<String> {
    match item.kind {
        // Built by `fill` (game_decl.rs).
        ItemKind::Game => None,
        ItemKind::Start => match decls.scenes.id(name) {
            Some(s) if prog.start.is_none() => {
                prog.start = Some(SceneId(s));
                None
            }
            Some(_) => None,
            None => Some(format!("a start that names no scene: {name}")),
        },
        ItemKind::Rng => {
            let seed = rng_seed(node);
            let r = named(&mut prog.rngs, &index.rngs, name)?;
            match seed {
                None => None,
                Some(Some(v)) => match u16::try_from(v) {
                    Ok(v) => {
                        r.seed = Some(v);
                        None
                    }
                    Err(_) => Some(format!("an rng seed past a u16: {name}")),
                },
                Some(None) => Some(format!("an rng seed that is no integer: {name}")),
            }
        }
        ItemKind::Pool => {
            let p = named(&mut prog.pools, &index.pools, name)?;
            p.recycle = item.pool_recycles();
            // A capacity named by a top-level `let` is that constant's
            // value (03 ▸ Pools: "a constant already followed").
            let cap = decls
                .syms
                .pools
                .get(name)
                .and_then(|p| p.capacity)
                .or_else(|| {
                    let k = token_after_bracket(node)?;
                    let v = folded
                        .literal(k)
                        .or_else(|| decls.constants.get(k).copied());
                    v.and_then(|v| u32::try_from(v).ok())
                });
            match cap.and_then(|c| u16::try_from(c).ok()) {
                Some(c) => {
                    p.capacity = c;
                    None
                }
                None => Some(format!("a pool with no capacity: {name}")),
            }
        }
        ItemKind::Actor => {
            let k = named(&mut prog.kinds, &index.kinds, name)?;
            k.hitbox = hitbox(node);
            None
        }
        // A `tileprops` or `tilepal` names its tileset: its data is the
        // tileset's, and its path is not.
        ItemKind::Tileprops => {
            let props = match super::asset_data::tileprops(decls, node, name) {
                Ok(p) => p,
                Err(why) => return Some(why),
            };
            let a = named(&mut prog.assets, &index.assets, name)?;
            match &mut a.data {
                ldh_ir::ast::AssetData::Tiles { props: have } => have.extend(props),
                data => *data = ldh_ir::ast::AssetData::Tiles { props },
            }
            None
        }
        ItemKind::Tilepal => None,
        // A `shade` item declares no name, so no `AssetId` numbers it
        // (decls.rs's ids are the symbols' named assets): its declaration
        // is appended after them, its pin's color as its name — no
        // identifier spells a color, so nothing references it and no
        // declaration's name collides. A pin the checker refuses beside
        // this (D-UNKNOWN-NAME) or the parser did (D-SYNTAX) carries no
        // data; a part of it nothing read is a gap, never a guess.
        ItemKind::Shade => {
            match super::asset_forms::shade(item) {
                Some((color, bytes, s)) => prog.assets.push(AssetDecl {
                    name: color,
                    origin,
                    kind: ldh_ir::ast::AssetKind::Shade,
                    path: None,
                    members: Vec::new(),
                    anims: Vec::new(),
                    parts: Vec::new(),
                    data: ldh_ir::ast::AssetData::ShadePin {
                        color: bytes,
                        shade: s,
                    },
                }),
                None => return Some("a shade item the typed AST cannot read".to_owned()),
            }
            None
        }
        _ => {
            let data = match item.kind {
                ItemKind::Sprite => super::asset_data::sprite(decls, node, name),
                ItemKind::Map => super::asset_maps::map(decls, item, node, name),
                ItemKind::Picture => super::asset_forms::picture(node, name),
                ItemKind::Font => Ok(super::asset_forms::font(item)),
                ItemKind::Canvas => Ok(super::asset_forms::canvas(item)),
                ItemKind::Palette => Ok(super::asset_forms::palette(node)),
                ItemKind::Animtiles => Ok(super::asset_forms::animtiles(decls, item, node)),
                ItemKind::Sfx => Ok(super::asset_tones::data(item).unwrap_or_default()),
                _ => Ok(ldh_ir::ast::AssetData::None),
            };
            let a = named(&mut prog.assets, &index.assets, name)?;
            match data {
                // A tileset's `tileprops` may come first.
                Ok(ldh_ir::ast::AssetData::None) => {}
                Ok(d) => a.data = d,
                Err(why) => return Some(why),
            }
            a.path = string_after(node, "from");
            // A frame or tile kind is indexed by a `u16` (`ExprKind::Frame`).
            if u16::try_from(a.members.len()).is_err() {
                return Some(format!("an asset of too many members: {name}"));
            }
            None
        }
    }
}

/// The token right after word `word` among `node`'s own tokens, if of
/// kind `kind`: its text.
fn token_after<'a>(node: Node<'a>, word: &str, kind: TokenKind) -> Option<&'a str> {
    let (start, _) = node.range();
    let text = node.text();
    let tokens: Vec<(TokenKind, &str)> = node
        .tokens()
        .map(|t| (t.kind, &text[t.start - start..t.end() - start]))
        .collect();
    let i = tokens
        .iter()
        .position(|(k, t)| *k == TokenKind::Ident && *t == word)?;
    tokens
        .get(i + 1)
        .filter(|(k, _)| *k == kind)
        .map(|(_, t)| *t)
}

/// The text inside the first `[ … ]` of `node`, trimmed.
fn token_after_bracket(node: Node<'_>) -> Option<&str> {
    let inside = node.text().split_once('[')?.1.split_once(']')?.0;
    Some(inside.trim())
}

/// An `rng` item's seed: None with no `seeded`, else its integer if one
/// follows. `seeded` is no reserved word (02), so it is read in the seed
/// position, after `rng` and the stream's name (`rng seeded seeded 5`).
fn rng_seed(node: Node<'_>) -> Option<Option<i64>> {
    let (start, _) = node.range();
    let text = node.text();
    let mut tokens = node
        .tokens()
        .skip(2)
        .map(|t| (t.kind, &text[t.start - start..t.end() - start]));
    let (kind, word) = tokens.next()?;
    if kind != TokenKind::Ident || word != "seeded" {
        return None;
    }
    Some(match tokens.next() {
        Some((TokenKind::Int, t)) => crate::expr::parse_int(t),
        _ => None,
    })
}

/// The string right after word `word` among `node`'s own tokens, its
/// quotes taken off and its escapes read (review rv107 F6).
fn string_after(node: Node<'_>, word: &str) -> Option<String> {
    let s = token_after(node, word, TokenKind::String)?;
    Some(super::asset_forms::unquote(s))
}

/// An actor's `hitbox WxH at (x, y)`, from its header.
fn hitbox(node: Node<'_>) -> Option<Hitbox> {
    let header = node.text().split('{').next().unwrap_or("");
    let rest = header.split_once("hitbox")?.1;
    let mut words = rest.split_whitespace();
    let (w, h) = words.next()?.split_once('x')?;
    let size = Size {
        width: w.parse().ok()?,
        height: h.parse().ok()?,
    };
    let after_at = rest.split_once(" at ").or_else(|| rest.split_once(" at("));
    let at = after_at.and_then(|(_, p)| {
        let p = p.trim();
        let inner = p.strip_prefix('(').unwrap_or(p).split(')').next()?;
        let (x, y) = inner.split_once(',')?;
        Some((x.trim().parse().ok()?, y.trim().parse().ok()?))
    });
    Some(Hitbox { size, at })
}
