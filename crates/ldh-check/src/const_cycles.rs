//! D-RECURSION in its second wording, `let A reads itself via B`: a
//! top-level `let` is evaluated at compile time (03 ▸ Inference), so one
//! whose value reads itself, through other `let`s or the `fn`s it calls,
//! has no value (`let A = B; let B = A`, or `let A = f()` with `f` reading
//! `A`). The interpreter stops on it (`Limit::ConstantCycle`); the checker
//! refuses it, once per cycle, at the first `let` of the cycle in source
//! order, as D-EVENT-CYCLE reports each cycle of events once. A cycle of
//! `fn`s alone is the callables' D-RECURSION (effects/callables.rs). A
//! table's cell is a compile-time value too, so a `let` that reads one by
//! name, `foes.X.hp`, and the cell that names the `let` (`X: A`) are a cycle
//! (review rv28 F6); a cell read any other way (`foes[i].hp`) is not
//! followed, since which cell it is is not known here. An array length or a
//! pool's capacity is written as a literal, so neither can be in a cycle.
//! A default a construction or call leaves out is evaluated with it
//! (start_reach.rs), so it is on the graph too, read outside a stored
//! template's holes: `let A: R = R()` with `R.x`'s default reading `A.x`
//! is `let A reads itself via the default of R.x` (review rv111 F3; a
//! cycle through a default with no `let` on it is default_cycles.rs's).

use std::collections::HashMap;

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::NodeKind;
use ldh_syntax::ast::{Item, ItemKind, Node};

use crate::const_let::descendants;
use crate::program::{CheckedProgram, NodeKey, Resolution};
use crate::start_reach::{Defaults, outside_holes};
use crate::symbols::Def;
use crate::ty::Ty;

const REMEDY: &str = "give one of them a value that reads none of the others";

/// A top-level `let` or `fn`, or a named row's cell (`foes.X.hp`): where
/// its name is, and the `let`s, `fn`s and cells it names, in source order.
struct Decl {
    name: String,
    /// How a message names it, when not by `name`: a default's.
    shown: Option<String>,
    is_let: bool,
    file: usize,
    at: (usize, usize),
    reads: Vec<String>,
}

/// The `let`s, `fn`s and cells (`foes.X.hp`) `n` names, by the checker's
/// resolution, in source order; `row_valued` where `n` is a `let`'s value
/// and the `let` is of no record type. A field of a `let` that names a row
/// (`H.hp`, `aliases`) reads that row's cell.
fn reads<'a>(
    program: &CheckedProgram<'a>,
    defaults: &Defaults<'a>,
    file: usize,
    nodes: impl Iterator<Item = Node<'a>>,
    row_valued: bool,
    aliases: &HashMap<String, String>,
) -> Vec<String> {
    let resolved = |d: Node<'_>| program.resolutions.get(&NodeKey::of(file, d)).cloned();
    let mut out = Vec::new();
    // The base of a cell's access, `foes.X` in `foes.X.hp`, which reads
    // that one cell, not its whole row.
    let mut bases = Vec::new();
    for d in nodes {
        // A default a construction or call leaves out is evaluated with
        // it (review rv111 F3).
        out.extend(
            defaults
                .left_out(program, file, d)
                .into_iter()
                .map(default_key),
        );
        match d.kind() {
            NodeKind::NameRef
                if matches!(resolved(d), Some(Resolution::Item(Def::Const | Def::Fn))) =>
            {
                out.push(d.text().trim().to_owned());
            }
            NodeKind::FieldExpr if bases.contains(&d.range()) => {}
            NodeKind::FieldExpr if aliased_cell(d, aliases).is_some() => {
                out.extend(aliased_cell(d, aliases));
            }
            NodeKind::FieldExpr => match cell_named(d, &resolved, 3) {
                Some(cell) => {
                    bases.extend(d.children().next().map(|b| b.range()));
                    out.push(cell);
                }
                // A row named whole stands for its record, every cell
                // read (rulings ▸ Forty-ninth round 20; review rv29 F5),
                // except in a `let` of no record type where it is typed as
                // the table's row, a value that reads no cell (`let R:
                // foes.Row = foes.B`, review rv32 F4). The checker records
                // a row's name as its row even where a record place
                // converts it (`let A: Foe = foes.X`), so the `let`'s type
                // decides.
                None if row_valued
                    && matches!(
                        program.expr_types.get(&NodeKey::of(file, d)),
                        Some(Ty::Row(..))
                    ) => {}
                None => out.extend(cell_named(d, &resolved, 2)),
            },
            _ => {}
        }
    }
    out
}

/// The cell `H.column` reads, where `H` is a `let` naming a row whole
/// (`let H: foes.Row = foes.B`, so `H.hp` is `foes.B.hp`): such a `let`
/// reads no cell itself (review rv32 F4), so its fields' reads are followed
/// here or a cycle through it is hidden (review rv33 F5).
fn aliased_cell(d: Node<'_>, aliases: &HashMap<String, String>) -> Option<String> {
    let key: String = d.text().split_whitespace().collect();
    let (base, column) = key.split_once('.')?;
    if column.contains('.') {
        return None;
    }
    aliases.get(base).map(|row| format!("{row}.{column}"))
}

/// Each top-level `let` of no record type whose value names a row whole,
/// in parentheses or not (`let H: foes.Row = foes.B`, `let H = foes.B`),
/// or another such `let`: its name and the row's key (`foes.B`). A local
/// of the same name hides it only within a body, where no `let`'s value
/// is.
fn row_aliases(program: &CheckedProgram<'_>) -> HashMap<String, String> {
    let mut named: Vec<(String, String)> = Vec::new();
    for (file, parse) in program.files.iter().enumerate() {
        for item in parse.file().items() {
            if item.kind != ItemKind::Const {
                continue;
            }
            let Some(b) = item.binding() else { continue };
            let (Some(name), Some(init)) = (b.name(), b.init()) else {
                continue;
            };
            if matches!(program.symbols.globals.get(name.text), Some(Ty::Record(_))) {
                continue;
            }
            let mut v = init.syntax();
            while v.kind() == NodeKind::ParenExpr {
                let Some(inner) = v.children().next() else {
                    break;
                };
                v = inner;
            }
            let resolved = |d: Node<'_>| program.resolutions.get(&NodeKey::of(file, d)).cloned();
            let target = match v.kind() {
                NodeKind::FieldExpr
                    if matches!(
                        program.expr_types.get(&NodeKey::of(file, v)),
                        Some(Ty::Row(..))
                    ) =>
                {
                    cell_named(v, &resolved, 2)
                }
                NodeKind::NameRef if matches!(resolved(v), Some(Resolution::Item(Def::Const))) => {
                    Some(v.text().trim().to_owned())
                }
                _ => None,
            };
            named.extend(target.map(|t| (name.text.to_owned(), t)));
        }
    }
    // A `let` naming another resolves to that one's row; a chain of them
    // that ends in no row, or loops, names none.
    let direct: HashMap<&str, &str> = named
        .iter()
        .map(|(n, t)| (n.as_str(), t.as_str()))
        .collect();
    let mut out = HashMap::new();
    for (name, _) in &named {
        let mut at = name.as_str();
        for _ in 0..=named.len() {
            match direct.get(at) {
                Some(t) if t.contains('.') => {
                    out.insert(name.clone(), (*t).to_owned());
                    break;
                }
                Some(t) => at = t,
                None => break,
            }
        }
    }
    out
}

/// The cell `table.ROW.column` (`segments` 3), or the row `table.ROW`
/// (`segments` 2), field expression `d` reads, as its key.
fn cell_named(
    d: Node<'_>,
    resolved: &dyn Fn(Node<'_>) -> Option<Resolution>,
    segments: usize,
) -> Option<String> {
    let key: String = d.text().split_whitespace().collect();
    if key.split('.').count() != segments {
        return None;
    }
    // The base is the first name the expression holds.
    let base = d
        .node
        .descendants()
        .into_iter()
        .map(|n| Node::new(n, d.source))
        .find(|n| n.kind() == NodeKind::NameRef)?;
    matches!(resolved(base), Some(Resolution::Item(Def::Table))).then_some(key)
}

/// Each cell of table `item`'s named rows, as a [`Decl`] reading the
/// `let`s its words name (a `.member` names none).
fn cells(
    program: &CheckedProgram<'_>,
    file: usize,
    item: &Item<'_>,
    aliases: &HashMap<String, String>,
    out: &mut Vec<Decl>,
) {
    let Some(table) = item.name() else { return };
    let columns = item.table_columns();
    for row in item.table_rows() {
        let Some(label) = row.0.words().next() else {
            continue;
        };
        // The row as a whole reads each of its cells.
        out.push(Decl {
            name: format!("{}.{}", table.text, label.text),
            shown: None,
            is_let: false,
            file,
            at: (label.token.start, label.token.end()),
            reads: columns
                .iter()
                .map(|c| format!("{}.{}.{}", table.text, label.text, c.text))
                .collect(),
        });
        for (cell, column) in row.cells().zip(&columns) {
            let mut reads = Vec::new();
            let mut stack = vec![cell.0];
            while let Some(n) = stack.pop() {
                if n.kind() == NodeKind::ImplicitMember {
                    continue;
                }
                // A cell's `H.hp` is a path.
                if matches!(n.kind(), NodeKind::Path | NodeKind::FieldExpr) {
                    reads.extend(aliased_cell(n, aliases));
                }
                reads.extend(
                    n.words()
                        .filter(|w| program.symbols.defs.get(w.text) == Some(&Def::Const))
                        .map(|w| w.text.to_owned()),
                );
                stack.extend(n.children());
            }
            out.push(Decl {
                name: format!("{}.{}.{}", table.text, label.text, column.text),
                shown: None,
                is_let: false,
                file,
                at: (label.token.start, label.token.end()),
                reads,
            });
        }
    }
}

/// The key of default `i` among the [`Decl`]s, which no name can be.
fn default_key(i: usize) -> String {
    format!("#{i}")
}

/// Every top-level `let` and `fn`, and every named row's cell, of the
/// program, in source order, then every default (outside a stored
/// template's holes, read where it is shown).
fn decls<'a>(program: &CheckedProgram<'a>, defaults: &Defaults<'a>) -> Vec<Decl> {
    let aliases = row_aliases(program);
    let mut out = Vec::new();
    for (file, parse) in program.files.iter().enumerate() {
        for item in parse.file().items() {
            let node = Node::new(item.syntax(), item.source_text());
            if item.kind == ItemKind::Table {
                cells(program, file, &item, &aliases, &mut out);
                continue;
            }
            let (name, body, is_let, row_valued) = match item.kind {
                ItemKind::Const => {
                    let Some(b) = item.binding() else { continue };
                    let (Some(name), Some(init)) = (b.name(), b.init()) else {
                        continue;
                    };
                    let record =
                        matches!(program.symbols.globals.get(name.text), Some(Ty::Record(_)));
                    (name, init.syntax(), true, !record)
                }
                ItemKind::Fn => match item.name() {
                    Some(name) => (name, node, false, false),
                    None => continue,
                },
                _ => continue,
            };
            out.push(Decl {
                name: name.text.to_owned(),
                shown: None,
                is_let,
                file,
                at: (name.token.start, name.token.end()),
                reads: reads(
                    program,
                    defaults,
                    file,
                    descendants(body),
                    row_valued,
                    &aliases,
                ),
            });
        }
    }
    for (i, d) in defaults.list.iter().enumerate() {
        out.push(Decl {
            name: default_key(i),
            shown: Some(d.describe()),
            is_let: false,
            file: d.file,
            at: d.expr.range(),
            reads: reads(
                program,
                defaults,
                d.file,
                outside_holes(d.expr),
                false,
                &aliases,
            ),
        });
    }
    out
}

/// The strongly connected sets of `edges` over `0..n`, each a component
/// id per vertex (Kosaraju's, iterative, linear in the graph).
fn components(n: usize, edges: &[Vec<usize>]) -> Vec<usize> {
    let mut order = Vec::with_capacity(n);
    let mut seen = vec![false; n];
    for s in 0..n {
        if seen[s] {
            continue;
        }
        seen[s] = true;
        let mut stack = vec![(s, 0usize)];
        while let Some((v, i)) = stack.pop() {
            if let Some(&w) = edges[v].get(i) {
                stack.push((v, i + 1));
                if !seen[w] {
                    seen[w] = true;
                    stack.push((w, 0));
                }
            } else {
                order.push(v);
            }
        }
    }
    let mut back = vec![Vec::new(); n];
    for (v, ws) in edges.iter().enumerate() {
        for &w in ws {
            back[w].push(v);
        }
    }
    let mut comp = vec![usize::MAX; n];
    for (c, &s) in order.iter().rev().enumerate() {
        if comp[s] != usize::MAX {
            continue;
        }
        comp[s] = c;
        let mut stack = vec![s];
        while let Some(v) = stack.pop() {
            for &w in &back[v] {
                if comp[w] == usize::MAX {
                    comp[w] = c;
                    stack.push(w);
                }
            }
        }
    }
    comp
}

/// D-RECURSION at each cycle of top-level `let`s, through `fn`s or not.
pub(crate) fn check<'a>(program: &CheckedProgram<'a>, defaults: &Defaults<'a>) -> Vec<Diagnostic> {
    let decls = decls(program, defaults);
    let index: HashMap<&str, usize> = decls
        .iter()
        .enumerate()
        .map(|(i, d)| (d.name.as_str(), i))
        .collect();
    let edges: Vec<Vec<usize>> = decls
        .iter()
        .map(|d| {
            d.reads
                .iter()
                .filter_map(|r| index.get(r.as_str()).copied())
                .collect()
        })
        .collect();
    let comp = components(decls.len(), &edges);
    let mut size: HashMap<usize, usize> = HashMap::new();
    for c in &comp {
        *size.entry(*c).or_default() += 1;
    }
    let mut reported = Vec::new();
    let mut out = Vec::new();
    for (i, d) in decls.iter().enumerate() {
        let c = comp[i];
        let cyclic = size[&c] > 1 || edges[i].contains(&i);
        if !d.is_let || !cyclic || reported.contains(&c) {
            continue;
        }
        reported.push(c);
        let Some(&next) = edges[i].iter().find(|&&w| comp[w] == c) else {
            continue;
        };
        let parse = &program.files[d.file];
        let d = Diagnostic::from_catalog_also(
            Code::Recursion,
            parse.span(d.at.0, d.at.1),
            &[
                ("kind", "let"),
                ("name", &d.name),
                (
                    "via",
                    decls[next].shown.as_ref().unwrap_or(&decls[next].name),
                ),
            ],
        )
        .expect("08's second wording for D-RECURSION")
        .with_remedy(REMEDY)
        .with_item(format!("let {}", d.name));
        out.push(d);
    }
    out
}
