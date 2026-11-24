//! D-LEGEND-SPAWN-SINGLE (08 Revisions 331 and 401, leaves `6YbD35` and
//! `EAPOna`): a legend entry that spawns a kind with no `in <pool>` makes
//! the kind's one actor, its single slot (04 §3: a single actor is a
//! one-slot pool), so on more than one cell of its map every cell past the
//! first made nothing, with no diagnostic and no run error. The cells are
//! counted per kind across the map's entries, since two entries spawning
//! one kind fill the same slot (review rv123 F2), and reported once per
//! kind, at the first entry on a cell, naming every entry on one. A map's
//! cells are its declaration's text (09 ▸ Map), so they are counted here,
//! its `{c*n}` runs expanded; a row asset_maps.rs cannot read is its gap,
//! and counts nothing.

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::ast::{ItemKind, Node};
use ldh_syntax::{NodeKind, Parse, TokenKind};

use super::Elab;
use super::asset_maps::{char_of, expand, grid_lines};
use crate::builtins::GLOBAL_GUARDED;

/// A legend entry that spawns a kind into its single slot, on `cells`
/// cells of its map.
struct Entry<'a> {
    kind: &'a str,
    /// The character literal, as written (`'@'`), and its range.
    ch: &'a str,
    at: (usize, usize),
    /// Where the kind's name ends, `spawn Dot`'s `t`.
    kind_end: usize,
    cells: usize,
}

/// The cells of every map that spawn one kind (see `spawn_demand`).
#[derive(Default)]
struct Demand<'p> {
    /// Cells with no pool, in the maps that report the diagnostic.
    singles: usize,
    /// The files of those maps.
    files: Vec<&'p Parse>,
    /// Cells already sent into each named pool.
    in_pools: Vec<(String, usize)>,
}

impl Demand<'_> {
    fn add_pooled(&mut self, pool: &str, cells: usize) {
        match self.in_pools.iter_mut().find(|(p, _)| p == pool) {
            Some((_, n)) => *n += cells,
            None => self.in_pools.push((pool.to_owned(), cells)),
        }
    }

    fn pooled(&self, pool: &str) -> usize {
        self.in_pools
            .iter()
            .find(|(p, _)| p == pool)
            .map_or(0, |(_, n)| *n)
    }
}

impl Elab<'_, '_> {
    /// D-LEGEND-SPAWN-SINGLE for each kind `entries`, map `node`'s legend
    /// entries, spawn with no pool on more than one cell between them.
    pub(super) fn legend_single(
        &self,
        parse: &Parse,
        node: Node<'_>,
        name: &str,
        entries: &[Node<'_>],
    ) -> Vec<Diagnostic> {
        let singles: Vec<Entry<'_>> = entries
            .iter()
            .filter_map(|e| self.single_entry(node, *e))
            .filter(|e| e.cells > 0)
            .collect();
        let mut out = Vec::new();
        for (i, first) in singles.iter().enumerate() {
            // Each kind once, at its first entry.
            if singles[..i].iter().any(|e| e.kind == first.kind) {
                continue;
            }
            let same: Vec<&Entry<'_>> = singles.iter().filter(|e| e.kind == first.kind).collect();
            let cells: usize = same.iter().map(|e| e.cells).sum();
            if cells < 2 {
                continue;
            }
            out.push(self.single_diagnostic(parse, name, &same, cells));
        }
        out
    }

    /// Entry `e`, if it spawns a declared kind with no pool.
    fn single_entry<'n>(&self, node: Node<'n>, e: Node<'n>) -> Option<Entry<'n>> {
        match self.spawn_entry(node, e)? {
            (entry, None) => Some(entry),
            _ => None,
        }
    }

    /// Entry `e`, if it spawns a declared kind, and the pool it names.
    fn spawn_entry<'n>(&self, node: Node<'n>, e: Node<'n>) -> Option<(Entry<'n>, Option<&'n str>)> {
        let names: Vec<_> = e.words().collect();
        let words: Vec<&str> = names.iter().map(|w| w.text).collect();
        let i = words.iter().position(|w| *w == "spawn")?;
        let kind = words.get(i + 1).copied()?;
        let kind_end = names[i + 1].token.end();
        self.decls.kinds.id(kind)?;
        let pool = (words.get(i + 2) == Some(&"in"))
            .then(|| words.get(i + 3).copied())
            .flatten();
        if words.get(i + 2) == Some(&"in") && pool.is_none() {
            return None;
        }
        let at = e.tokens().find(|t| t.kind == TokenKind::Char)?;
        let ch = at.text(node.source);
        let cells = cells_of(node, char_of(ch)?);
        let entry = Entry {
            kind,
            ch,
            at: (at.start, at.end()),
            kind_end,
            cells,
        };
        Some((entry, pool))
    }

    /// What every map of the program spawns of `kind`, as the suggestion
    /// would leave it: the cells of each map that reports the diagnostic
    /// (two cells or more of the kind with no pool), and the cells already
    /// sent into each named pool, which a suggested pool must hold too.
    fn spawn_demand(&self, kind: &str) -> Demand<'_> {
        let mut demand = Demand::default();
        for parse in self.files {
            for item in parse.file().items() {
                if item.kind != ItemKind::Map || self.decls.syms.refused(&item) {
                    continue;
                }
                let node = Node::new(item.syntax(), item.source_text());
                let mut single = 0;
                for d in node.node.descendants() {
                    if d.kind != NodeKind::LegendEntry {
                        continue;
                    }
                    let Some((e, pool)) = self.spawn_entry(node, Node::new(d, node.source)) else {
                        continue;
                    };
                    if e.kind != kind {
                        continue;
                    }
                    match pool {
                        Some(p) => demand.add_pooled(p, e.cells),
                        None => single += e.cells,
                    }
                }
                if single >= 2 {
                    demand.singles += single;
                    if !demand.files.iter().any(|f| std::ptr::eq(*f, parse)) {
                        demand.files.push(parse);
                    }
                }
            }
        }
        demand
    }

    /// The diagnostic for the kind of `same`, its entries on a cell, which
    /// stand on `cells` cells between them.
    fn single_diagnostic(
        &self,
        parse: &Parse,
        map: &str,
        same: &[&Entry<'_>],
        cells: usize,
    ) -> Diagnostic {
        let first = same[0];
        let kind = first.kind;
        let cells_text = cells.to_string();
        let fallback = self.pool_name(kind);
        let demand = self.spawn_demand(kind);
        let pool = self.pool_of(kind, &demand);
        let mut d = Diagnostic::from_catalog(
            Code::LegendSpawnSingle,
            parse.span(first.at.0, first.at.1),
            &[
                ("ch", first.ch),
                ("map", map),
                ("kind", kind),
                ("cells", &cells_text),
                ("pool", pool.unwrap_or(&fallback)),
            ],
        )
        .expect("08's template for D-LEGEND-SPAWN-SINGLE");
        if same.len() > 1 {
            let chars: Vec<&str> = same.iter().map(|e| e.ch).collect();
            let (last, rest) = chars.split_last().expect("two entries or more");
            d.message.push_str(&format!(
                "; entries {} and {last} each spawn it",
                rest.join(", ")
            ));
        }
        let d = match pool {
            Some(p) => d.with_remedy(format!("spawn into a pool of {kind}: spawn {kind} in {p}")),
            None => d,
        };
        // Two files each reporting the kind would each declare the new
        // pool: no suggestion where one declaration cannot serve both.
        let one_declaration = pool.is_some() || demand.files.len() <= 1;
        if !one_declaration {
            return d;
        }
        pooled(d, parse, same, pool, &fallback, demand.singles)
    }

    /// The first pool of `kind` by name whose slots hold `demand`: the
    /// cells the suggestion sends into it and those already sent. A pool
    /// whose capacity is not a literal is not offered.
    fn pool_of(&self, kind: &str, demand: &Demand) -> Option<&str> {
        let mut pools: Vec<_> = self
            .decls
            .syms
            .pools
            .iter()
            .filter(|(_, p)| p.kind == kind)
            .collect();
        pools.sort_by_key(|(n, _)| **n);
        pools
            .into_iter()
            .find(|(n, p)| {
                p.capacity
                    .is_some_and(|c| c as usize >= demand.singles + demand.pooled(n))
            })
            .map(|(n, _)| *n)
    }

    /// The pool name the remedy offers for `kind`: its name lowercased and
    /// made plural (`Dot` gives `dots`, `Boss` `bosses`), or, where that is
    /// a reserved word, a built-in a declaration may not shadow, or a name
    /// the program declares, `<name>_pool` (`Tile` gives `tile_pool`), with
    /// a number after it while that is taken too.
    fn pool_name(&self, kind: &str) -> String {
        let taken = |n: &str| {
            ldh_syntax::is_reserved(n)
                || GLOBAL_GUARDED.contains(&n)
                || self.decls.syms.defs.contains_key(n)
        };
        let lower = lower_first(kind);
        let plural = plural(&lower);
        if !taken(&plural) {
            return plural;
        }
        let base = format!("{lower}_pool");
        let mut name = base.clone();
        let mut n = 2;
        while taken(&name) {
            name = format!("{base}{n}");
            n += 1;
        }
        name
    }
}

/// `d` with the suggestion that spawns `same`'s entries into `pool`, or
/// where the kind has none into a new pool `fallback` of `cells` slots
/// declared at the file's end: the cells past the first then spawn too,
/// and a new pool spends RAM, so a suggestion (rulings ▸ Hundred-twenty-
/// first round 4).
fn pooled(
    d: Diagnostic,
    parse: &Parse,
    same: &[&Entry<'_>],
    pool: Option<&str>,
    fallback: &str,
    cells: usize,
) -> Diagnostic {
    let name = pool.unwrap_or(fallback);
    let with = same.iter().try_fold(d.clone(), |d, e| {
        d.with_suggestion(
            parse.span(e.kind_end, e.kind_end),
            "",
            format!(" in {name}"),
        )
    });
    let with = match pool {
        Some(_) => with,
        None => with.and_then(|d| {
            let src = parse.source();
            let end = src.len();
            let lead = if src.ends_with('\n') || src.is_empty() {
                ""
            } else {
                "\n"
            };
            let kind = same[0].kind;
            d.with_suggestion(
                parse.span(end, end),
                "",
                format!("{lead}pool {name}: {kind}[{cells}]\n"),
            )
        }),
    };
    with.unwrap_or(d)
}

/// How many cells of map `node` hold `ch`: none where its text is missing
/// or a row has a malformed run.
fn cells_of(node: Node<'_>, ch: char) -> usize {
    let Some(raw) = node
        .tokens()
        .find(|t| t.kind == TokenKind::RawString)
        .map(|t| t.text(node.source))
    else {
        return 0;
    };
    let mut n = 0;
    for line in grid_lines(raw) {
        let Some(row) = expand(line) else { return 0 };
        n += row.iter().filter(|c| **c == ch).count();
    }
    n
}

/// `kind` with its first letter lowercased: `Dot` gives `dot`.
fn lower_first(kind: &str) -> String {
    let mut cs = kind.chars();
    let first: String = cs
        .next()
        .map(|c| c.to_lowercase().collect())
        .unwrap_or_default();
    format!("{first}{}", cs.as_str())
}

/// The English plural of `word`: `ies` for a `y` after a consonant
/// (`enemies`), `es` after a hissing ending, else `s`, in the case of its
/// last letter (`sPIES`, `bOSSES`).
fn plural(word: &str) -> String {
    let hissing = ["s", "x", "z", "ch", "sh"];
    let lower = word.to_ascii_lowercase();
    let upper = word.chars().last().is_some_and(|c| c.is_ascii_uppercase());
    let cased = |s: &str| {
        if upper {
            s.to_ascii_uppercase()
        } else {
            s.to_owned()
        }
    };
    if let Some(stem) = word.strip_suffix(['y', 'Y'])
        && stem
            .chars()
            .last()
            .is_some_and(|c| c.is_ascii_alphabetic() && !"aeiouAEIOU".contains(c))
    {
        format!("{stem}{}", cased("ies"))
    } else if hissing.iter().any(|e| lower.ends_with(e)) {
        format!("{word}{}", cased("es"))
    } else {
        format!("{word}{}", cased("s"))
    }
}
