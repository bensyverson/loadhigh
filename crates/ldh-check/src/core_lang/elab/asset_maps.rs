//! A map's run-time data into the typed AST (leaf JOXGM2; ldh-ir
//! `MapData`), read from its CST: its options, its text literal's rows
//! through its legend and `{c*n}` runs (09 ▸ Map), and its legend spawns in
//! reading order. What the typed AST cannot say is a gap
//! (program_facts.rs), never a guess: a grid character the legend lacks,
//! rows of two widths, a malformed run, a map with no cells, a cell size
//! other than 8 or 16, an `edits` count past a `u16`, an option written
//! twice, `ram` with `edits`. A name another check refuses (a legend kind
//! its tileset lacks, D-UNKNOWN-NAME; a character the legend gives twice,
//! D-MEMBER-TWICE, legend_kinds.rs) leaves the map without data, as does a
//! map whose tileset is not known, which 03 allows (a bare `map`, Revision
//! 122): the interpreter stops where it reads such a map. A legend spawn's
//! arguments are typed with the items (legend_args.rs), which fills them
//! into the spawns read here.

use ldh_ir::ast::{KindId, LegendSpawn, MapCells, MapData, MapStorage, PoolId};
use ldh_syntax::ast::{Item, Node};
use ldh_syntax::{NodeKind, TokenKind};

use super::Decls;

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
    spawn: Option<(KindId, Option<PoolId>)>,
}

/// A map's data: its options, its rows read through its legend, and its
/// legend spawns, their arguments not yet typed.
pub(super) fn map(
    decls: &Decls<'_, '_>,
    item: &Item<'_>,
    node: Node<'_>,
    name: &str,
) -> Result<ldh_ir::ast::AssetData, String> {
    match read_map(decls, item, node, name) {
        Ok(m) => Ok(ldh_ir::ast::AssetData::Map(m)),
        Err(Unread::Skip) => Ok(ldh_ir::ast::AssetData::None),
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
    let (cell, storage) = options(node, name)?;
    let mut legend: Vec<Entry> = Vec::new();
    for d in item.syntax().descendants() {
        if d.kind != NodeKind::LegendEntry {
            continue;
        }
        let e = entry(decls, Node::new(d, node.source), kinds, name)?;
        // D-MEMBER-TWICE's (legend_kinds.rs ▸ legend_twice).
        if legend.iter().any(|x| x.ch == e.ch) {
            return Err(Unread::Skip);
        }
        legend.push(e);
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
                    args: Vec::new(),
                });
            }
        }
        rows.push(row);
    }
    if rows.windows(2).any(|w| w[0].len() != w[1].len()) {
        return Err(format!("a map whose rows differ in width: {name}").into());
    }
    // 09 ▸ Map gives a map of no cells no meaning.
    if rows.first().is_none_or(Vec::is_empty) {
        return Err(format!("a map with no cells: {name}").into());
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

/// `cell N` (8 when unwritten) and where the cells live. 09 and the typed
/// AST hold `cell 8` and `cell 16` alone, and an `edits` count in a `u16`;
/// no part says what an option written twice, or `ram` with `edits`,
/// means. Each of those is a gap.
fn options(node: Node<'_>, name: &str) -> Result<(u8, MapStorage), String> {
    let mut cell = 8;
    let (mut ram, mut edits, mut double) = (false, None, false);
    let mut seen: Vec<&str> = Vec::new();
    for opt in node.children().filter(|c| c.kind() == NodeKind::MapOpt) {
        let word = opt.words().next().map_or("", |w| w.text);
        if seen.contains(&word) {
            return Err(format!("a map option written twice: {word} of {name}"));
        }
        seen.push(word);
        let int = opt
            .tokens()
            .find(|t| t.kind == TokenKind::Int)
            .and_then(|t| crate::expr::parse_int(t.text(node.source)));
        match word {
            "cell" => {
                cell = match int {
                    Some(8) => 8,
                    Some(16) => 16,
                    _ => return Err(format!("a map cell size other than 8 or 16: {name}")),
                }
            }
            "ram" => ram = true,
            "double" => double = true,
            "edits" => {
                let n = int.and_then(|v| u16::try_from(v).ok());
                edits = Some(n.ok_or_else(|| format!("an edits count past a u16: {name}"))?);
            }
            _ => {}
        }
    }
    let cells = match (ram, edits) {
        (true, Some(_)) => return Err(format!("a map both ram and edits: {name}")),
        (false, Some(n)) => MapCells::Edits(n),
        (true, None) => MapCells::Ram,
        (false, None) => MapCells::Rom,
    };
    Ok((cell, MapStorage { cells, double }))
}

/// `'w': empty spawn Walker in walkers`, read; a spawn's arguments are
/// legend_args.rs's.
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
pub(super) fn char_of(text: &str) -> Option<char> {
    let inner = text.strip_prefix('\'')?.strip_suffix('\'')?;
    let mut cs = inner.chars();
    let c = cs.next()?;
    (cs.next().is_none() && c != '\\').then_some(c)
}

/// A raw string's lines: the text between its `"""`s, less the empty
/// first and last lines the delimiters stand on, and less each line's
/// `\r`, so a file saved with CRLF line ends reads as one with LF.
pub(super) fn grid_lines(raw: &str) -> Vec<&str> {
    let inner = raw
        .strip_prefix("\"\"\"")
        .and_then(|s| s.strip_suffix("\"\"\""))
        .unwrap_or(raw);
    let mut lines: Vec<&str> = inner
        .split('\n')
        .map(|l| l.strip_suffix('\r').unwrap_or(l))
        .collect();
    if lines.first().is_some_and(|l| l.trim().is_empty()) {
        lines.remove(0);
    }
    if lines.last().is_some_and(|l| l.trim().is_empty()) {
        lines.pop();
    }
    lines
}

/// A row with each `{c*n}` run expanded; None for a malformed run.
pub(super) fn expand(line: &str) -> Option<Vec<char>> {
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
