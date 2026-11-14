//! The resolver's oracle: over every corpus program, its `resolutions`
//! table equals today's checker's on every key both record, it never
//! disagrees with a scope decision the desugarer made, and each key only
//! one of them records falls in a class named here, with its reason.

use std::collections::BTreeMap;
use std::path::Path;

use ldh_check::core_lang::debug::resolved;
use ldh_check::{NodeKey, Resolution};

fn sources_in(dir: &str) -> Vec<(String, String)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(dir);
    let mut paths: Vec<_> = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "ldh"))
        .collect();
    paths.sort();
    paths
        .into_iter()
        .map(|p| {
            (
                p.display().to_string(),
                std::fs::read_to_string(&p).unwrap(),
            )
        })
        .collect()
}

fn corpus() -> Vec<(String, String)> {
    [
        "fixtures/programs",
        "fixtures/parse/s4",
        "fixtures/parse/design",
        "fixtures/parse/checker",
    ]
    .into_iter()
    .flat_map(sources_in)
    .chain(extra_inputs())
    .collect()
}

/// Forms the corpus lacks, checked here as corpus programs are: a write
/// and a compound write through a chain with a declared base (review rv43
/// M3), and the `?.` statements desugared as a chain write is (M4).
fn extra_inputs() -> Vec<(String, String)> {
    let chain = "actor B 8x8 {\n  m: B? = none\n  hp: u8 = 0\n  q: ring<u8, 4>\n  \
                 loop { yield }\n}\nvar b: B? = none\nproc f(p: B?) {\n  b?.hp = 1\n  \
                 b?.m?.hp += 2\n  p?.m?.hp = 3\n  b?.q.push(1)\n  p?.m?.q.push(2)\n}\n\
                 test T1 \"t\" {\n  set b?.hp = 3\n  set b?.m?.hp = 4\n}\n";
    vec![("extra/chain_writes.ldh".to_owned(), chain.to_owned())]
}

/// The byte ranges of `parse`'s items whose bodies the Core does not hold
/// yet (tables, rasters, rng, the manifest, assets: `ItemBody::Other`).
fn outside_core(parse: &ldh_syntax::Parse) -> Vec<(usize, usize)> {
    use ldh_syntax::ast::{ItemKind, Node};
    parse
        .file()
        .items()
        .filter(|it| {
            !matches!(
                it.kind,
                ItemKind::Fn
                    | ItemKind::Proc
                    | ItemKind::Task
                    | ItemKind::Var
                    | ItemKind::Const
                    | ItemKind::Actor
                    | ItemKind::Scene
                    | ItemKind::Test
                    | ItemKind::Record
                    | ItemKind::Union
                    | ItemKind::Table
                    | ItemKind::Raster
            )
        })
        .map(|it| Node::new(it.syntax(), it.source_text()).range())
        .collect()
}

/// The spans of each table cell and each scene `map` setting, whose names
/// today's checker records no resolution for and the resolver does (review
/// rv47 F1: both are in the Core now).
fn unresolved_today(parse: &ldh_syntax::Parse) -> Vec<(usize, usize)> {
    use ldh_syntax::NodeKind;
    use ldh_syntax::ast::Node;
    let mut out = Vec::new();
    let mut stack = vec![Node::new(parse.root(), parse.source())];
    while let Some(n) = stack.pop() {
        if matches!(n.kind(), NodeKind::Cell | NodeKind::MapDecl) {
            out.push(n.range());
        }
        stack.extend(n.children());
    }
    out
}

/// Why a key is in one table only, or None for a key no class explains.
fn class(
    only_new: bool,
    key: &NodeKey,
    res: &Resolution,
    src: &str,
    outside: &[(usize, usize)],
) -> Option<&'static str> {
    let callee = src[key.end..].starts_with('(');
    if only_new {
        if callee
            && !matches!(
                res,
                Resolution::Item(ldh_check::Def::Fn | ldh_check::Def::Proc | ldh_check::Def::Task)
            )
        {
            return Some(
                "a callee that is no declared callable (a built-in, a record, an imported \
                 record, a local): today's checker records a callee only when it is one \
                 (args.rs ▸ declared_call)",
            );
        }
        let rest = &src[key.end..];
        let method = rest.starts_with('.')
            && rest[1..]
                .trim_start_matches(|c: char| c.is_alphanumeric() || c == '_')
                .starts_with('(');
        if method {
            return Some(
                "a method call's receiver named bare (`todo.pop()` in a let-else): today's \
                 checker records no resolution for it there",
            );
        }
        if outside.iter().any(|&(s, e)| s <= key.start && key.end <= e) {
            return Some(
                "a table cell's name or a scene map setting's index: today's checker \
                 resolves neither (table.rs reads a constant's type by its name alone)",
            );
        }
        return None;
    }
    if outside.iter().any(|&(s, e)| s <= key.start && key.end <= e) {
        return Some(
            "in a table, raster, rng or other item the Core holds as ItemBody::Other: its \
             expressions are not desugared yet",
        );
    }
    None
}

#[test]
fn the_resolver_agrees_with_todays_resolutions_on_every_corpus_program() {
    let mut mismatched = Vec::new();
    let mut drift = Vec::new();
    let mut unexplained = Vec::new();
    let mut classes: BTreeMap<&str, usize> = BTreeMap::new();
    let mut shared = 0;
    for (name, src) in corpus() {
        let parses = [ldh_syntax::check(&name, &src)];
        if name.starts_with("extra/") {
            assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
            let today = ldh_check::check(&parses).diagnostics;
            assert!(today.is_empty(), "{name}: {today:?}");
        }
        let outside = outside_core(&parses[0]);
        let unresolved = unresolved_today(&parses[0]);
        // The walk's own table: `check`'s is the resolver's since the
        // cut-over (leaf kVipam).
        let old = ldh_check::core_lang::debug::walk_resolutions(&parses);
        let new = resolved(&parses);
        drift.extend(new.drift.iter().map(|d| format!("{name}: {d}")));
        for (k, v) in &new.table {
            match old.get(k) {
                Some(o) if o == v => shared += 1,
                Some(o) => mismatched.push(format!(
                    "{name}: {:?} {:?}: today {o:?}, resolver {v:?}",
                    k.kind,
                    &src[k.start..k.end]
                )),
                None => match class(true, k, v, &src, &unresolved) {
                    Some(c) => *classes.entry(c).or_default() += 1,
                    None => unexplained.push(format!(
                        "resolver only {:?} {v:?} | {:?} {name}",
                        k.kind,
                        &src[k.start..k.end]
                    )),
                },
            }
        }
        for (k, v) in &old {
            if new.table.contains_key(k) {
                continue;
            }
            match class(false, k, v, &src, &outside) {
                Some(c) => *classes.entry(c).or_default() += 1,
                None => unexplained.push(format!(
                    "today only {:?} {v:?} | {:?} {name}",
                    k.kind,
                    &src[k.start..k.end]
                )),
            }
        }
    }
    let show = |v: &[String]| v.iter().take(40).cloned().collect::<Vec<_>>().join("\n");
    assert!(drift.is_empty(), "{} drift:\n{}", drift.len(), show(&drift));
    assert!(
        mismatched.is_empty(),
        "{} of {} shared keys differ:\n{}",
        mismatched.len(),
        shared + mismatched.len(),
        show(&mismatched)
    );
    let mut groups: BTreeMap<String, (usize, String)> = BTreeMap::new();
    for u in &unexplained {
        let (head, ex) = u.split_once(" | ").unwrap();
        let g = groups.entry(head.to_owned()).or_insert((0, ex.to_owned()));
        g.0 += 1;
    }
    let grouped: Vec<String> = groups
        .iter()
        .map(|(h, (n, ex))| format!("{n:5} {h}  e.g. {ex}"))
        .collect();
    assert!(
        unexplained.is_empty(),
        "{} keys in one table only, no class:\n{}",
        unexplained.len(),
        grouped.join("\n")
    );
    assert!(shared > 1000, "only {shared} shared keys");
    // Each class is listed above with its reason; on 2026-11-12 the corpus
    // had 5060 shared keys, 282 callees, 1 receiver and 29 keys in Other
    // items. A test's `set` place was a class of 117 keys until leaf
    // `WTbOg5` desugared it.
    assert!(!classes.is_empty());
}
