//! An asset's run-time data into the typed AST (leaf JOXGM2; ldh-ir
//! `AssetData`), read from its CST: a sprite's animations (`run: [run1,
//! run2] every 8`), a tileset's `tileprops`, and a map's options, its text
//! literal's rows through its legend and `{c*n}` runs (09 ▸ Map), and its
//! legend spawns in reading order. Each is read where today's checker
//! reads the same nodes (looks.rs ▸ anim_frames, tiles.rs ▸ tile_props and
//! TileIndex, legend_kinds.rs). What the typed AST cannot say is a gap
//! (program_facts.rs), never a guess: a grid character the legend lacks,
//! rows of two widths, a malformed run, a legend spawn with arguments. A
//! name another check refuses (a frame the sprite lacks, a legend kind its
//! tileset lacks, a spawn of no kind) leaves the asset without data, as
//! does a map whose tileset is not known, which 03 allows (a bare `map`,
//! Revision 122): the interpreter stops where it reads such a map.

use ldh_ir::ast::{
    Animation, AssetData, FieldIx, KindId, LegendSpawn, MapData, MapStorage, TileProp,
};
use ldh_syntax::ast::{Item, Node};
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

/// Why a map's data is not read: a name another check refuses, or a map
/// 03 allows that has no known tileset (no data, no gap); or a gap.
enum Unread {
    Skip,
    Gap(String),
}

impl From<String> for Unread {
    fn from(why: String) -> Self {
        Unread::Gap(why)
    }
}

/// One legend entry: its character, its tile kind, if one, and its spawn.
struct Entry {
    ch: char,
    kind: Option<u16>,
    spawn: Option<(KindId, Option<ldh_ir::ast::PoolId>)>,
}

/// A map's data: its options, its rows read through its legend, and its
/// legend spawns.
pub(super) fn map(
    decls: &Decls<'_, '_>,
    item: &Item<'_>,
    node: Node<'_>,
    name: &str,
) -> Result<AssetData, String> {
    match read_map(decls, item, node, name) {
        Ok(m) => Ok(AssetData::Map(m)),
        Err(Unread::Skip) => Ok(AssetData::None),
        Err(Unread::Gap(why)) => Err(why),
    }
}

fn read_map(
    decls: &Decls<'_, '_>,
    item: &Item<'_>,
    node: Node<'_>,
    name: &str,
) -> Result<MapData, Unread> {
    let set = decls.map_sets.get(name).ok_or(Unread::Skip)?;
    let (tileset, _) = decls.asset(set).ok_or(Unread::Skip)?;
    let kinds = decls
        .members
        .get(set)
        .map(Vec::as_slice)
        .unwrap_or_default();
    let (cell, storage) = options(node);
    let mut legend: Vec<Entry> = Vec::new();
    for d in item.syntax().descendants() {
        if d.kind != NodeKind::LegendEntry {
            continue;
        }
        legend.push(entry(decls, Node::new(d, node.source), kinds, name)?);
    }
    let raw = node
        .tokens()
        .find(|t| t.kind == TokenKind::RawString)
        .map(|t| t.text(node.source))
        .ok_or_else(|| Unread::Gap(format!("a map with no text: {name}")))?;
    let mut rows = Vec::new();
    let mut spawns = Vec::new();
    for (r, line) in grid_lines(raw).into_iter().enumerate() {
        let chars = expand(line).ok_or_else(|| Unread::Gap(lacks(name)))?;
        let mut row = Vec::with_capacity(chars.len());
        for (c, ch) in chars.into_iter().enumerate() {
            let e = legend
                .iter()
                .find(|e| e.ch == ch)
                .ok_or_else(|| Unread::Gap(lacks(name)))?;
            row.push(e.kind);
            if let Some((kind, pool)) = e.spawn {
                spawns.push(LegendSpawn {
                    row: u16::try_from(r).map_err(|_| format!("a map too tall: {name}"))?,
                    col: u16::try_from(c).map_err(|_| format!("a map too wide: {name}"))?,
                    kind,
                    pool,
                });
            }
        }
        rows.push(row);
    }
    if rows.windows(2).any(|w| w[0].len() != w[1].len()) {
        return Err(format!("a map whose rows differ in width: {name}").into());
    }
    Ok(MapData {
        tileset,
        cell,
        storage,
        rows,
        spawns,
    })
}

fn lacks(name: &str) -> String {
    format!("a map cell whose character the legend lacks: {name}")
}

/// `cell N` (8 when unwritten) and where the cells live.
fn options(node: Node<'_>) -> (u8, MapStorage) {
    let mut cell = 8;
    let (mut ram, mut edits, mut double) = (false, None, false);
    for opt in node.children().filter(|c| c.kind() == NodeKind::MapOpt) {
        let word = opt.words().next().map_or("", |w| w.text);
        let int = opt
            .tokens()
            .find(|t| t.kind == TokenKind::Int)
            .and_then(|t| crate::expr::parse_int(t.text(node.source)));
        match word {
            "cell" => cell = int.and_then(|v| u8::try_from(v).ok()).unwrap_or(8),
            "ram" => ram = true,
            "double" => double = true,
            "edits" => edits = int.and_then(|v| u16::try_from(v).ok()),
            _ => {}
        }
    }
    let storage = match (double, edits, ram) {
        (true, _, _) => MapStorage::Double,
        (false, Some(n), _) => MapStorage::Edits(n),
        (false, None, true) => MapStorage::Ram,
        (false, None, false) => MapStorage::Rom,
    };
    (cell, storage)
}

/// `'w': empty spawn Walker in walkers`, read.
fn entry<'a>(
    decls: &Decls<'a, '_>,
    e: Node<'a>,
    kinds: &[&str],
    map: &str,
) -> Result<Entry, Unread> {
    let ch_text = e
        .tokens()
        .find(|t| t.kind == TokenKind::Char)
        .map(|t| t.text(e.source))
        .ok_or_else(|| Unread::Gap(format!("a legend entry with no character: {map}")))?;
    let ch = char_of(ch_text).ok_or_else(|| {
        Unread::Gap(format!(
            "a legend character the elaborator cannot read: {map}"
        ))
    })?;
    if e.child(NodeKind::Args).is_some() {
        return Err(format!("a legend spawn with arguments: {map}").into());
    }
    let words: Vec<&str> = e.words().map(|w| w.text).collect();
    let mut i = 0;
    let mut kind = None;
    // A named point (`'A': point A`) gives its cell no tile kind and makes
    // nothing; no built-in reads its name yet.
    if words.first() == Some(&"point") {
        return Ok(Entry {
            ch,
            kind: None,
            spawn: None,
        });
    }
    if let Some(w) = words.first().filter(|w| **w != "spawn") {
        // D-UNKNOWN-NAME's (legend_kinds.rs).
        let k = kinds
            .iter()
            .position(|k| k == w)
            .and_then(|k| u16::try_from(k).ok())
            .ok_or(Unread::Skip)?;
        kind = Some(k);
        i = 1;
    }
    let mut spawn = None;
    if words.get(i) == Some(&"spawn") {
        // Neither checker refuses a legend spawn of no kind, or into a pool
        // of another kind, so each is a gap rather than a skip.
        let k = words
            .get(i + 1)
            .and_then(|k| decls.kinds.id(k))
            .ok_or_else(|| Unread::Gap(format!("a legend spawn of no actor kind: {map}")))?;
        let pool = match (words.get(i + 2), words.get(i + 3)) {
            (Some(&"in"), Some(p)) => match decls.pool(p) {
                Some((pid, pk)) if pk.0 == k => Some(pid),
                _ => {
                    return Err(Unread::Gap(format!(
                        "a legend spawn into no pool of its kind: {map}"
                    )));
                }
            },
            _ => None,
        };
        spawn = Some((KindId(k), pool));
    }
    Ok(Entry { ch, kind, spawn })
}

/// The one character a char literal (`'w'`) writes; an escape is not read.
fn char_of(text: &str) -> Option<char> {
    let inner = text.strip_prefix('\'')?.strip_suffix('\'')?;
    let mut cs = inner.chars();
    let c = cs.next()?;
    (cs.next().is_none() && c != '\\').then_some(c)
}

/// A raw string's lines: the text between its `"""`s, less the empty
/// first and last lines the delimiters stand on.
fn grid_lines(raw: &str) -> Vec<&str> {
    let inner = raw
        .strip_prefix("\"\"\"")
        .and_then(|s| s.strip_suffix("\"\"\""))
        .unwrap_or(raw);
    let mut lines: Vec<&str> = inner.split('\n').collect();
    if lines.first().is_some_and(|l| l.trim().is_empty()) {
        lines.remove(0);
    }
    if lines.last().is_some_and(|l| l.trim().is_empty()) {
        lines.pop();
    }
    lines
}

/// A row with each `{c*n}` run expanded; None for a malformed run.
fn expand(line: &str) -> Option<Vec<char>> {
    let mut out = Vec::new();
    let mut cs = line.chars().peekable();
    while let Some(c) = cs.next() {
        if c != '{' {
            out.push(c);
            continue;
        }
        let ch = cs.next()?;
        if cs.next()? != '*' {
            return None;
        }
        let mut n = String::new();
        loop {
            match cs.next()? {
                '}' => break,
                d if d.is_ascii_digit() => n.push(d),
                _ => return None,
            }
        }
        let n: usize = n.parse().ok()?;
        out.extend(std::iter::repeat_n(ch, n));
    }
    Some(out)
}
