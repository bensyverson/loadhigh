//! The asset forms an author is told of rather than left to a gap (rulings
//! ▸ Eighty-second round 5, 6, 8 and 9; leaf `9qubaH`): a map option
//! written twice (D-MEMBER-TWICE), a map that is both `ram` and `edits`,
//! a `cell` other than 8 or 16, an `edits` count past a `u16` and a map of
//! no cells (D-MAP-OPTION), a map row of another width
//! (D-MAP-ROW-WIDTH) and a cell whose character the legend does not name
//! (D-MAP-CELL-CHARACTER), a `{c*n}` run no map grammar reads (D-SYNTAX), a
//! legend spawn entry naming no tile kind (D-LEGEND-NO-TILE), a legend spawn
//! of a kind with no pool on more than
//! one cell (D-LEGEND-SPAWN-SINGLE, legend_single.rs), an animation with
//! no `every` (D-ANIM-NO-EVERY),
//! an animation whose cycle passes the 2-byte counter (D-COUNT-RANGE at its
//! `every`), a picture's or sprite's size of no whole tiles (D-ASSET-SIZE,
//! rulings ▸ Eighty-ninth round 5, question 573 (a)) and an `animtiles`
//! whose frames span tilesets (D-ANIMTILES-TILESET, review rv107 F4), and
//! an inline `sfx`'s note or length out of range (asset_tones.rs).
//! Each is read from the CST, as the walk read its checks, and
//! kept whatever else the program reports (moved_checks.rs). asset_maps.rs
//! and asset_data.rs ask the same functions here, so a refused map or
//! sprite has no data and no gap.

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::ast::{Item, ItemKind, Node};
use ldh_syntax::{NodeKind, Parse, Token, TokenKind};

use super::Elab;

/// The longest cycle the runtime's 2-byte animation counter holds (09 ▸
/// Animations; question 438).
pub(super) const MAX_CYCLE: u32 = 65_535;

/// The largest `every` an animation of `frames` frames takes, so that its
/// cycle, `every` × frames, fits [`MAX_CYCLE`].
pub(super) fn max_every(frames: usize) -> u32 {
    MAX_CYCLE / u32::try_from(frames.max(1)).unwrap_or(u32::MAX)
}

/// An animation's `every` count token, if written.
pub(super) fn every_token(def: Node<'_>) -> Option<Token> {
    let source = def.source;
    def.tokens()
        .skip_while(|t| !(t.kind == TokenKind::Ident && t.text(source) == "every"))
        .nth(1)
}

/// An animation's frame names, as written.
pub(super) fn frame_names(def: Node<'_>) -> Vec<&str> {
    let source = def.source;
    def.tokens()
        .skip_while(|t| t.kind != TokenKind::LBrack)
        .take_while(|t| t.kind != TokenKind::RBrack)
        .filter(|t| t.kind == TokenKind::Ident)
        .map(|t| t.text(source))
        .collect()
}

/// An animation's rate: its `every` count where that is from 1 to the
/// largest its frames allow; None where it is refused (unwritten, or out
/// of range).
pub(super) fn rate(def: Node<'_>) -> Option<u16> {
    let t = every_token(def)?;
    let v = crate::expr::parse_int(t.text(def.source))?;
    let max = i64::from(max_every(frame_names(def).len()));
    (1..=max)
        .contains(&v)
        .then(|| u16::try_from(v).ok())
        .flatten()
}

/// One map refusal: its code, the token it stands at, and its holes.
pub(super) struct MapFault {
    pub code: Code,
    pub at: Token,
    pub args: Vec<(&'static str, String)>,
}

/// Map `node`'s refused options and shape, in source order: each option
/// written twice, `cell` other than 8 or 16, `edits` past a `u16`, both
/// `ram` and `edits`, and a text of no cells.
pub(super) fn map_faults(node: Node<'_>, name: &str) -> Vec<MapFault> {
    let source = node.source;
    let mut out = Vec::new();
    let mut seen: Vec<&str> = Vec::new();
    let (mut ram, mut edits) = (None, None);
    for opt in node.children().filter(|c| c.kind() == NodeKind::MapOpt) {
        let Some(word) = opt.words().next() else {
            continue;
        };
        if seen.contains(&word.text) {
            out.push(MapFault {
                code: Code::MemberTwice,
                at: word.token,
                args: vec![
                    ("member", word.text.to_owned()),
                    ("owner", format!("map {name}")),
                ],
            });
            continue;
        }
        seen.push(word.text);
        let int = opt.tokens().find(|t| t.kind == TokenKind::Int);
        let value = int.and_then(|t| crate::expr::parse_int(t.text(source)));
        let count = int.map_or("", |t| t.text(source));
        match word.text {
            "cell" if !matches!(value, Some(8 | 16)) => out.push(MapFault {
                code: Code::MapOption,
                at: int.unwrap_or(word.token),
                args: vec![
                    (
                        "problem",
                        format!("is cell {count}, and a map's cells are 8 or 16 pixels"),
                    ),
                    ("fix", "write cell 8 or cell 16".to_owned()),
                ],
            }),
            "edits" if value.and_then(|v| u16::try_from(v).ok()).is_none() => {
                out.push(MapFault {
                    code: Code::MapOption,
                    at: int.unwrap_or(word.token),
                    args: vec![
                        (
                            "problem",
                            format!("logs edits {count}, past the 65535 a map can log"),
                        ),
                        ("fix", "write an edits count up to 65535, or ram".to_owned()),
                    ],
                });
            }
            "edits" => edits = Some((word.token, count)),
            "ram" => ram = Some(word.token),
            _ => {}
        }
    }
    if let (Some(r), Some((e, n))) = (ram, edits) {
        out.push(MapFault {
            code: Code::MapOption,
            at: if r.start > e.start { r } else { e },
            args: vec![
                ("problem", format!("declares both ram and edits {n}")),
                (
                    "fix",
                    format!(
                        "keep one: ram keeps every cell in RAM, edits {n} logs up to {n} changes to a ROM map"
                    ),
                ),
            ],
        });
    }
    if let Some(raw) = node.tokens().find(|t| t.kind == TokenKind::RawString)
        && no_cells(raw.text(source))
    {
        out.push(MapFault {
            code: Code::MapOption,
            at: raw,
            args: vec![
                ("problem", "has no cells".to_owned()),
                (
                    "fix",
                    "write at least one row of cells between its \"\"\" lines".to_owned(),
                ),
            ],
        });
    }
    out
}

/// Whether a map's text holds no cell once its `{c*n}` runs expand (09 ▸
/// Map gives such a map no meaning): every row blank or zero runs alone
/// (`{.*0}`). A map with a cell and a blank row is a row of another width,
/// and a malformed run a syntax error, each refused by [`grid_faults`].
pub(super) fn no_cells(raw: &str) -> bool {
    use super::asset_maps::{expand, grid_lines};
    grid_lines(raw)
        .into_iter()
        .all(|l| expand(l).is_some_and(|cells| cells.is_empty()))
}

/// The word legend entry `e` starts with where it names no tile kind
/// before it, `spawn` (`'@': spawn Hero`) or `point` (`'p': point Start`;
/// rulings ▸ Eighty-third round 1), which D-LEGEND-NO-TILE refuses.
pub(super) fn entry_without_tile(e: Node<'_>) -> Option<&'static str> {
    let w = e.words().next()?;
    ["spawn", "point"].into_iter().find(|k| *k == w.text)
}

/// One fault of a map's text: the author's grid, not a gap. Each names the
/// map in its message; the code is in [`Elab::map_refusals`].
pub(super) enum GridFault {
    /// A row whose width differs from the map's (D-MAP-ROW-WIDTH).
    RowWidth {
        row: usize,
        cells: usize,
        width: usize,
        at: std::ops::Range<usize>,
    },
    /// A cell whose character the legend does not name
    /// (D-MAP-CELL-CHARACTER).
    Cell {
        row: usize,
        col: usize,
        ch: char,
        at: std::ops::Range<usize>,
    },
    /// A `{c*n}` run no map grammar reads (D-SYNTAX).
    Run {
        found: String,
        multi: bool,
        at: std::ops::Range<usize>,
    },
}

/// Map `node`'s grid faults, in reading order: a row of another width, a
/// cell whose character the legend does not name, and a `{c*n}` run no
/// grammar reads. The map's width is its first row with cells; a blank row
/// is compared with it too. A repeat's cells name their character once,
/// where it is written.
pub(super) fn grid_faults(node: Node<'_>) -> Vec<GridFault> {
    let Some(raw) = node.tokens().find(|t| t.kind == TokenKind::RawString) else {
        return Vec::new();
    };
    let legend: Vec<char> = node
        .node
        .descendants()
        .into_iter()
        .filter(|d| d.kind == NodeKind::LegendEntry)
        .filter_map(|d| {
            let e = Node::new(d, node.source);
            let t = e.tokens().find(|t| t.kind == TokenKind::Char)?;
            super::asset_maps::char_of(t.text(node.source))
        })
        .collect();
    let rows = super::asset_maps::grid_rows(raw.text(node.source), raw.start);
    let mut out = Vec::new();
    let mut widths: Vec<(usize, usize)> = Vec::new();
    let mut named = None;
    for (r, row) in rows.iter().enumerate() {
        match super::asset_maps::cells(row.text, row.at) {
            Err(f) => out.push(GridFault::Run {
                at: f.at..f.at + f.found.len(),
                found: f.found,
                multi: f.multi,
            }),
            Ok(cells) => {
                widths.push((r, cells.len()));
                for c in cells {
                    if !legend.contains(&c.ch) && named != Some((r, c.at)) {
                        out.push(GridFault::Cell {
                            row: r + 1,
                            col: c.col + 1,
                            ch: c.ch,
                            at: c.at..c.at + c.ch.len_utf8(),
                        });
                        named = Some((r, c.at));
                    }
                }
            }
        }
    }
    if let Some(&(_, width)) = widths
        .iter()
        .find(|(_, w)| *w > 0)
        .or_else(|| widths.first())
    {
        for &(r, cells) in &widths {
            if cells != width {
                let row = &rows[r];
                out.push(GridFault::RowWidth {
                    row: r + 1,
                    cells,
                    width,
                    at: row.at..row.at + row.text.len(),
                });
            }
        }
    }
    out
}

/// `n` as a cell count: `1 cell`, `0 cells`, `2 cells`.
fn cells_word(n: usize) -> String {
    if n == 1 {
        "1 cell".to_owned()
    } else {
        format!("{n} cells")
    }
}

impl Elab<'_, '_> {
    /// Reports every refusal [`map_faults`], [`entry_without_tile`] and
    /// the sprites' animations find, in every file.
    pub(super) fn asset_refusals(&mut self) {
        let files = self.files;
        for parse in files {
            for item in parse.file().items() {
                if self.decls.syms.refused(&item) {
                    continue;
                }
                let node = Node::new(item.syntax(), item.source_text());
                let name = item.name().map_or("", |n| n.text);
                match item.kind {
                    ItemKind::Map => self.map_refusals(parse, &item, node, name),
                    ItemKind::Sprite => {
                        self.size_refusal(parse, node, item.kind, name);
                        self.anim_refusals(parse, node, name);
                    }
                    ItemKind::Picture => self.size_refusal(parse, node, item.kind, name),
                    ItemKind::Animtiles => self.animtiles_tileset(parse, &item, name),
                    ItemKind::Sfx => self.tone_refusals(parse, &item, name),
                    _ => {}
                }
            }
        }
        self.label.clear();
    }

    /// D-ASSET-SIZE (question 573 (a)): a picture's or sprite's size of no
    /// whole tiles, at its size.
    fn size_refusal(&mut self, parse: &Parse, node: Node<'_>, kind: ItemKind, name: &str) {
        let Some((at, size, (w, h))) = super::asset_forms::size_fault(node, kind) else {
            return;
        };
        let kind_word = if kind == ItemKind::Sprite {
            "sprite"
        } else {
            "picture"
        };
        let args = [
            ("kind", kind_word),
            ("name", name),
            ("size", &format!("{}x{}", size.width, size.height)),
            ("fix", &format!("{w}x{h}")),
        ];
        let d = catalog(parse, Code::AssetSize, at, &args);
        self.label = format!("{kind_word} {name}");
        self.report_moved(vec![d]);
    }

    /// D-ANIMTILES-TILESET (04 §7 ▸ Background tile animation; review
    /// rv107 F4): an `animtiles` whose frames are each some tileset's kind
    /// but not all one tileset's, at the first frame the first frame's
    /// tileset lacks. A frame no tileset declares is D-UNKNOWN-NAME's.
    fn animtiles_tileset(&mut self, parse: &Parse, item: &ldh_syntax::ast::Item<'_>, name: &str) {
        let sets = &self.decls.syms.tilesets;
        let members = &self.decls.members;
        let set_of = |frame: &str| {
            sets.iter()
                .copied()
                .find(|s| members.get(s).is_some_and(|ks| ks.contains(&frame)))
        };
        let lists = item.frame_lists();
        let frames: Vec<_> = lists.iter().flat_map(|(_, ns)| ns.iter()).collect();
        let holds_all = |set: &str| {
            members
                .get(set)
                .is_some_and(|ks| frames.iter().all(|f| ks.contains(&f.text)))
        };
        if frames.iter().any(|f| set_of(f.text).is_none()) || sets.iter().any(|s| holds_all(s)) {
            return;
        }
        let Some(first) = frames.first() else {
            return;
        };
        let Some(b_set) = set_of(first.text) else {
            return;
        };
        let lacks = |f: &str| !members.get(b_set).is_some_and(|ks| ks.contains(&f));
        let Some(a) = frames.iter().find(|f| lacks(f.text)) else {
            return;
        };
        let Some(a_set) = set_of(a.text) else {
            return;
        };
        let list = lists
            .iter()
            .find(|(_, ns)| ns.iter().any(|n| n.token.start == a.token.start))
            .map(|(_, ns)| ns.iter().map(|n| n.text).collect::<Vec<_>>().join(", "))
            .unwrap_or_default();
        let d = catalog(
            parse,
            Code::AnimtilesTileset,
            a.token,
            &[
                ("name", name),
                ("frames", &list),
                ("a", a.text),
                ("a_set", a_set),
                ("b", first.text),
                ("b_set", b_set),
            ],
        );
        self.label = format!("animtiles {name}");
        self.report_moved(vec![d]);
    }

    /// D-MAP-NO-TILESET's cause and remedy for map `name`, when its tileset
    /// is not known (rulings ▸ Hundred-fourteenth round 2, question 891
    /// (b)): it writes no `tiles` option (one naming no tileset is
    /// D-UNKNOWN-NAME's), and no one tileset declares every kind of its
    /// legend, or two or more do (tiles.rs ▸ build reads the map's tileset
    /// the same way).
    fn tileset_fault(&self, item: &Item<'_>, name: &str) -> Option<(String, String)> {
        if crate::tiles::tiles_option_name(item).is_some() || self.decls.map_sets.contains_key(name)
        {
            return None;
        }
        let mut kinds = crate::tiles::legend_kinds(item.syntax(), item.source_text());
        let mut seen = std::collections::HashSet::new();
        kinds.retain(|k| seen.insert(*k));
        let sets = self.decls.syms.tiles.tileset_kinds();
        let mut fits: Vec<&str> = sets
            .iter()
            .filter(|(_, ks)| kinds.iter().all(|k| ks.contains(k)))
            .map(|(s, _)| *s)
            .collect();
        fits.sort_unstable();
        let mut all: Vec<&str> = sets.keys().copied().collect();
        all.sort_unstable();
        let join = |names: &[&str], last: &str| match names {
            [rest @ .., one] if !rest.is_empty() => format!("{} {last} {one}", rest.join(", ")),
            _ => names.join(""),
        };
        let write = "write tiles NAME in the map's options";
        Some(match (kinds.first(), fits.len()) {
            (None, _) => (
                "its legend names no tile kind to find one by".to_owned(),
                format!("{write}, naming the tileset its legend's kinds come from"),
            ),
            (Some(first), _) if all.is_empty() => (
                format!("no tileset declares {first}, its legend's first kind"),
                format!(
                    "declare a tileset of the legend's kinds, tiles NAME ({}), and {}",
                    kinds.join(", "),
                    write
                ),
            ),
            // One tileset, short of some kinds: naming it would not check,
            // so the remedy is the kinds it lacks (review rv182).
            (Some(_), 0) if all.len() == 1 => {
                let set = all[0];
                let missing: Vec<&str> = kinds
                    .iter()
                    .copied()
                    .filter(|k| !sets[set].contains(k))
                    .collect();
                (
                    format!("{set} does not declare {}", join(&missing, "or")),
                    format!(
                        "declare {} in {set}, and write tiles {set} in the map's options",
                        join(&missing, "and")
                    ),
                )
            }
            (Some(_), 0) => (
                format!(
                    "no one tileset declares every kind of its legend ({})",
                    kinds.join(", ")
                ),
                format!(
                    "{write}, naming one of {}, or declare every kind in one tileset",
                    join(&all, "or")
                ),
            ),
            _ => (
                format!(
                    "{} {} every kind of its legend",
                    join(&fits, "and"),
                    if fits.len() == 2 {
                        "both declare"
                    } else {
                        "all declare"
                    }
                ),
                {
                    let options: Vec<String> = fits.iter().map(|s| format!("tiles {s}")).collect();
                    let options: Vec<&str> = options.iter().map(String::as_str).collect();
                    format!("write {} in the map's options", join(&options, "or"))
                },
            ),
        })
    }

    fn map_refusals(&mut self, parse: &Parse, item: &Item<'_>, node: Node<'_>, name: &str) {
        let mut diags = Vec::new();
        if let (Some(n), Some((why, fix))) = (item.name(), self.tileset_fault(item, name)) {
            let at = parse.span(n.token.start, n.token.end());
            let d = Diagnostic::from_catalog(
                Code::MapNoTileset,
                at,
                &[("map", name), ("why", &why), ("fix", &fix)],
            );
            diags.push(d.expect("08's template for D-MAP-NO-TILESET"));
        }
        for f in map_faults(node, name) {
            let mut args: Vec<(&str, &str)> = Vec::new();
            if f.code == Code::MapOption {
                args.push(("map", name));
            }
            args.extend(f.args.iter().map(|(k, v)| (*k, v.as_str())));
            diags.push(catalog(parse, f.code, f.at, &args));
        }
        for f in grid_faults(node) {
            diags.push(match f {
                GridFault::RowWidth {
                    row,
                    cells,
                    width,
                    at,
                } => {
                    let (row, cells, width) =
                        (row.to_string(), cells_word(cells), cells_word(width));
                    catalog_at(
                        parse,
                        Code::MapRowWidth,
                        at,
                        &[
                            ("map", name),
                            ("row", &row),
                            ("cells", &cells),
                            ("width", &width),
                        ],
                    )
                }
                GridFault::Cell { row, col, ch, at } => {
                    let (row, col, ch) = (row.to_string(), col.to_string(), ch.to_string());
                    catalog_at(
                        parse,
                        Code::MapCellCharacter,
                        at,
                        &[("map", name), ("row", &row), ("col", &col), ("ch", &ch)],
                    )
                }
                GridFault::Run { found, multi, at } => {
                    let expected = if multi {
                        "a repeat of one character: a repeat takes one character"
                    } else {
                        "a repeat, {c*n}, of one character"
                    };
                    catalog_at(
                        parse,
                        Code::Syntax,
                        at,
                        &[
                            ("found", &found),
                            ("expected", expected),
                            ("help", "ldh help drawing"),
                        ],
                    )
                }
            });
        }
        let entries: Vec<Node<'_>> = node
            .node
            .descendants()
            .into_iter()
            .filter(|d| d.kind == NodeKind::LegendEntry)
            .map(|d| Node::new(d, node.source))
            .collect();
        for e in entries.iter().copied() {
            let Some(word) = entry_without_tile(e) else {
                continue;
            };
            let Some(at) = e.tokens().find(|t| t.kind == TokenKind::Char) else {
                continue;
            };
            let Some(colon) = e.tokens().find(|t| t.kind == TokenKind::Colon) else {
                continue;
            };
            let ch = at.text(node.source);
            let rest = node.source[colon.end()..e.range().1].trim();
            let kind = self.remedy_kind(&entries, name);
            let entry = kind.map_or_else(String::new, |k| format!("{ch}: {k} {rest}"));
            let d = catalog(
                parse,
                Code::LegendNoTile,
                at,
                &[("ch", ch), ("map", name), ("entry", &entry)],
            );
            // With no kind to name, the entry is withheld (08's row).
            diags.push(match kind {
                Some(_) => d,
                None => d.with_remedy(format!(
                    "name the tile under it: write a tile kind before {word}"
                )),
            });
        }
        diags.extend(self.legend_single(parse, node, name, &entries));
        self.label = format!("map {name}");
        self.report_moved(diags);
    }

    /// The tile kind D-LEGEND-NO-TILE's remedy offers: the first the
    /// legend names, else the map's tileset's first, else none.
    fn remedy_kind<'n>(&'n self, entries: &[Node<'n>], map: &str) -> Option<&'n str> {
        let named = entries.iter().find_map(|e| {
            let w = e.words().next()?;
            (!matches!(w.text, "spawn" | "point")).then_some(w.text)
        });
        let set = || {
            let set = self.decls.map_sets.get(map)?;
            self.decls.members.get(set)?.first().copied()
        };
        named.or_else(set)
    }

    fn anim_refusals(&mut self, parse: &Parse, node: Node<'_>, name: &str) {
        let Some(defs) = node.child(NodeKind::Anims) else {
            return;
        };
        let source = node.source;
        let mut diags = Vec::new();
        for def in defs.children().filter(|c| c.kind() == NodeKind::AnimDef) {
            let Some(anim) = def.words().next() else {
                continue;
            };
            let frames = frame_names(def);
            let Some(every) = every_token(def) else {
                let d = catalog(
                    parse,
                    Code::AnimNoEvery,
                    anim.token,
                    &[
                        ("anim", anim.text),
                        ("sprite", name),
                        ("frames", &frames.join(", ")),
                    ],
                );
                // The remedy's rate after the list: a rate is a choice, so a
                // suggestion (diagnostics audit ▸ Part 1).
                let close = def.tokens().find(|t| t.kind == TokenKind::RBrack);
                let d = match close {
                    Some(t) if !def.has_word("every") => {
                        let n = max_every(frames.len()).clamp(1, 8);
                        d.clone()
                            .with_suggestion(
                                parse.span(t.end(), t.end()),
                                "",
                                format!(" every {n}"),
                            )
                            .unwrap_or(d)
                    }
                    _ => d,
                };
                diags.push(d);
                continue;
            };
            if rate(def).is_some() || every.kind != TokenKind::Int {
                continue;
            }
            let max = max_every(frames.len()).to_string();
            let d = catalog(
                parse,
                Code::CountRange,
                every,
                &[
                    ("form", "every"),
                    ("value", every.text(source)),
                    ("min", "1"),
                    ("max", &max),
                ],
            )
            .with_remedy(format!(
                "write a count from 1 to {max}: {}'s {} of every N ticks are one cycle, which the animation counter holds up to {MAX_CYCLE} ticks",
                anim.text,
                match frames.len() {
                    1 => "1 frame".to_owned(),
                    n => format!("{n} frames"),
                }
            ));
            let span = parse.span(every.start, every.end());
            let d = crate::counts::clamped(
                d,
                span,
                every.text(source),
                1,
                i64::from(max_every(frames.len())),
            );
            diags.push(d);
        }
        self.label = format!("sprite {name}");
        self.report_moved(diags);
    }
}

/// `code` at token `at` of `parse`, with 08's first wording.
fn catalog(parse: &Parse, code: Code, at: Token, args: &[(&str, &str)]) -> Diagnostic {
    Diagnostic::from_catalog(code, parse.span(at.start, at.end()), args)
        .expect("08's template, filled with its holes")
}

/// `code` at bytes `at` of `parse`, with 08's first wording.
fn catalog_at(
    parse: &Parse,
    code: Code,
    at: std::ops::Range<usize>,
    args: &[(&str, &str)],
) -> Diagnostic {
    Diagnostic::from_catalog(code, parse.span(at.start, at.end), args)
        .expect("08's template, filled with its holes")
}
