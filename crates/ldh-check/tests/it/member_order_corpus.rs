//! D-ORDER over the corpus (leaf gqE9yV): no example game, fixture or
//! test program puts a field after a handler or its script, so the
//! checker's rule refuses none of them.

use std::path::{Path, PathBuf};

fn ldh_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries {
        let p = e.unwrap().path();
        if p.is_dir() {
            ldh_files(&p, out);
        } else if p.extension().is_some_and(|x| x == "ldh") {
            out.push(p);
        }
    }
}

fn corpus() -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut out = Vec::new();
    for dir in [
        "examples",
        "fixtures/programs",
        "fixtures/band",
        "fixtures/parse",
        "fixtures/agents",
        "fixtures/diagnostics",
        "crates/ldh-std/std",
    ] {
        // A folder that moved would be skipped in silence: name it.
        assert!(root.join(dir).is_dir(), "{dir} is gone; repoint the corpus");
        ldh_files(&root.join(dir), &mut out);
    }
    for c in std::fs::read_dir(root.join("crates")).unwrap() {
        ldh_files(&c.unwrap().path().join("tests"), &mut out);
    }
    out.sort();
    out.dedup();
    out
}

#[test]
fn no_corpus_program_puts_a_field_after_a_handler_or_its_script() {
    let files = corpus();
    assert!(files.len() > 100, "found only {} programs", files.len());
    let mut found = Vec::new();
    for p in &files {
        let text = std::fs::read_to_string(p).unwrap();
        let parse = ldh_syntax::parse(&p.display().to_string(), &text);
        for d in ldh_syntax::member_order(&parse) {
            found.push(format!(
                "{}:{}: {}",
                d.primary.file, d.primary.line, d.message
            ));
        }
    }
    assert!(found.is_empty(), "{}", found.join("\n"));
}
