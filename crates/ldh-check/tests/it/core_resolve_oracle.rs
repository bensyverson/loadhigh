//! The resolver over every corpus program: it never disagrees with a
//! scope decision the desugarer made. Until the walk's typing was deleted
//! (question 428 (c), leaf `n3OK3g`) its table was also held to the walk's
//! own, key by key; the walk is gone, and the resolver's table is the
//! checker's.

use std::path::Path;

use ldh_check::core_lang::debug::resolved;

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

#[test]
fn the_resolver_never_drifts_from_the_desugarer_on_every_corpus_program() {
    let mut drift = Vec::new();
    let mut keys = 0;
    for (name, src) in corpus() {
        let parses = [ldh_syntax::check(&name, &src)];
        if name.starts_with("extra/") {
            assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
            let today = ldh_check::check(&parses).diagnostics;
            assert!(today.is_empty(), "{name}: {today:?}");
        }
        let new = resolved(&parses);
        keys += new.table.len();
        drift.extend(new.drift.iter().map(|d| format!("{name}: {d}")));
    }
    let show = |v: &[String]| v.iter().take(40).cloned().collect::<Vec<_>>().join("\n");
    assert!(drift.is_empty(), "{} drift:\n{}", drift.len(), show(&drift));
    // On 2026-11-12 the corpus had 5060 keys both tables recorded.
    assert!(keys > 1000, "only {keys} keys");
}
