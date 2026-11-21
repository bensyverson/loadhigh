//! The seed programs: the corpus (the S4 programs, the RPG example, S6's
//! error programs and its subject agents' programs, fixtures/programs), the std
//! modules and the design parts' `ldh` blocks frozen in
//! fixtures/parse/design, each one file, in path order.

use std::path::{Path, PathBuf};

use ldh_fuzz::SeedProgram;

/// The repo's root.
pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Where the seeds are read from, relative to the root.
const DIRS: [&str; 7] = [
    "fixtures/parse/s4",
    "examples/rpg",
    "fixtures/diagnostics/s6",
    "fixtures/agents",
    "fixtures/programs",
    "crates/ldh-std/std",
    "fixtures/parse/design",
];

fn ldh_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            ldh_files(&path, out);
        } else if path.extension().is_some_and(|x| x == "ldh") {
            out.push(path);
        }
    }
}

/// Every seed program.
pub fn seeds() -> Vec<SeedProgram> {
    let root = root();
    let mut paths = Vec::new();
    for d in DIRS {
        ldh_files(&root.join(d), &mut paths);
    }
    paths.sort();
    let seeds: Vec<SeedProgram> = paths
        .iter()
        .map(|p| SeedProgram {
            name: p
                .strip_prefix(&root)
                .unwrap_or(p)
                .to_string_lossy()
                .into_owned(),
            source: std::fs::read_to_string(p).expect("a readable seed"),
        })
        .collect();
    assert!(seeds.len() > 100, "{} seeds", seeds.len());
    seeds
}

/// The seeds named, in this order.
pub fn named(names: &[&str]) -> Vec<SeedProgram> {
    let all = seeds();
    names
        .iter()
        .map(|n| {
            all.iter()
                .find(|s| s.name == *n)
                .unwrap_or_else(|| panic!("no seed {n}"))
                .clone()
        })
        .collect()
}
