//! The core crates do no I/O, spawn no processes, and assume no threads and no
//! wall clock, so they compile to `wasm32` unchanged (design part 07 ▸
//! Portability). Every crate under `crates/` is core unless it is named in
//! [`HOST_CRATES`], so a new crate is held to the rule until someone decides
//! otherwise; the count of core crates is asserted, so no check passes on zero.
//! Three layers enforce the rule, each covering what the others cannot.
//!
//! **Clippy, type-resolved.** Each core crate must be a library whose `lib.rs`
//! carries `#![forbid(...)]` of [`scan::IO_LINTS`] (checked here, comments and
//! strings ignored; a core crate with a binary target fails). That turns on,
//! for the library and its unit tests: the print macros (`print!`,
//! `println!`, `eprint!`, `eprintln!`) and `dbg!`, and the functions and types
//! the workspace's `clippy.toml` lists (`std::fs`, `std::env` reads and
//! writes, `std::io`'s stdin, stdout and stderr, `std::process`'s `Command`,
//! `exit` and `abort`, `std::net`'s sockets, `std::thread`'s spawning and
//! sleeping, `Instant` and `SystemTime`). Clippy resolves paths, so an alias
//! (`use std as s;` then `s::fs::read`) is caught, and `forbid` means no inner
//! `allow` can switch a lint back off. It misses: code a `cfg` compiles out on
//! the checking host, any function or type the lists do not name, and
//! anything at all when clippy is not run (the pre-commit hook runs it).
//!
//! **Source scan, textual.** This test scans each core crate's `src/`, every
//! `cfg` included, for paths into `std`, ignoring comments and string
//! literals, and flags: all of `std::fs`, `std::process`, `std::net`,
//! `std::thread`, `std::env` and `std::os`; anything in `std::time` but
//! [`scan::PURE_TIME`]; `std::io`'s [`scan::IO_HANDLES`]; and a glob of all
//! of `std`. Being a text scan, it misses an alias, a path through an
//! imported module (`use std::io;` then `io::stdin()`), a path built inside a
//! macro from separate tokens, and a module file outside `src/` pulled in by
//! `#[path]`; clippy catches all but the macro case where it compiles. It is
//! also stricter than the rule: the pure parts of `std::os` (`std::os::raw`)
//! and `std::env!` are flagged too, so write `core::ffi` and `env!`.
//!
//! **Dependencies, resolved.** `cargo metadata` names each core crate's normal
//! dependencies by package, so a table-form (`[dependencies.ldh-assets]`) or
//! renamed (`oracle = { package = "ldh-oracle", .. }`) dependency on a host
//! crate is caught. Dev- and build-dependencies are allowed: tests and
//! `build.rs` run only on the host.
//!
//! Not checked by any layer: I/O reached through a third-party dependency
//! (design part 07 ▸ Dependencies admits only serde and serde_json), and a
//! core crate's `tests/` and `build.rs`, which run only on the host.

use std::fs;
use std::path::{Path, PathBuf};

mod deps;
mod lexer;
mod scan;

use deps::{host_dependencies, metadata, normal_dependencies};
use scan::{forbidden_uses, lint_forbids_missing};

/// The crates allowed to touch files, gbcli and the clock.
///
/// `ldh-web` is the browser host's binding: it does no I/O itself and its
/// lib.rs forbids the I/O lints, but it links `ldh-assets` for `parts` (the
/// composition of a parted sprite's sheets), which a core crate may not do.
/// Moving `parts` into a pure crate would make it core.
const HOST_CRATES: [&str; 5] = ["ldh", "ldh-assets", "ldh-gbcli", "ldh-oracle", "ldh-web"];

fn crates_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crates/ldh has a parent")
        .to_path_buf()
}

fn core_crates() -> Vec<PathBuf> {
    let mut crates: Vec<PathBuf> = fs::read_dir(crates_dir())
        .expect("crates/ is readable")
        .map(|entry| entry.expect("a readable entry").path())
        .filter(|path| path.join("Cargo.toml").is_file())
        .filter(|path| {
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            !HOST_CRATES.contains(&name)
        })
        .collect();
    crates.sort();
    crates
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).expect("a readable source directory") {
        let path = entry.expect("a readable entry").path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}

#[test]
fn core_crates_name_no_forbidden_std_module() {
    let crates = core_crates();
    assert_eq!(
        crates.len(),
        21,
        "the 16 core crates of design part 07, and ldh-player, ldh-art, ldh-plan, ldh-apu and ldh-music"
    );
    let mut problems = Vec::new();
    for krate in crates {
        let mut files = Vec::new();
        rust_files(&krate.join("src"), &mut files);
        for file in files {
            let source = fs::read_to_string(&file).expect("readable source");
            for finding in forbidden_uses(&source) {
                problems.push(format!(
                    "{}:{}: std::{}",
                    file.display(),
                    finding.line,
                    finding.path
                ));
            }
        }
    }
    assert!(
        problems.is_empty(),
        "core crates must do no I/O (design part 07 ▸ Portability):\n{}",
        problems.join("\n")
    );
}

#[test]
fn core_crates_depend_on_no_host_crate() {
    let root = crates_dir()
        .parent()
        .expect("a workspace root")
        .to_path_buf();
    let metadata = metadata(&root);
    let core = metadata
        .packages
        .iter()
        .filter(|p| !HOST_CRATES.contains(&p.name.as_str()))
        .count();
    assert_eq!(
        core, 21,
        "the 16 core crates of design part 07, and ldh-player, ldh-art, ldh-plan, ldh-apu and ldh-music"
    );
    let problems = host_dependencies(&metadata);
    assert!(
        problems.is_empty(),
        "a core crate depends on a host crate:\n{}",
        problems.join("\n")
    );
}

/// Rulings ▸ Eighty-eighth round 18: one crate spawns and speaks to gbcli,
/// and the converter reaches it directly, not through the oracle.
#[test]
fn ldh_assets_reaches_gbcli_through_the_driver_crate_not_the_oracle() {
    let root = crates_dir()
        .parent()
        .expect("a workspace root")
        .to_path_buf();
    let metadata = metadata(&root);
    let assets = normal_dependencies(&metadata, "ldh-assets");
    assert!(assets.contains(&"ldh-gbcli".to_owned()), "{assets:?}");
    assert!(!assets.contains(&"ldh-oracle".to_owned()), "{assets:?}");
    let oracle = normal_dependencies(&metadata, "ldh-oracle");
    assert!(oracle.contains(&"ldh-gbcli".to_owned()), "{oracle:?}");
}

#[test]
fn every_core_lib_forbids_the_io_lints() {
    let crates = core_crates();
    assert_eq!(
        crates.len(),
        21,
        "the 16 core crates of design part 07, and ldh-player, ldh-art, ldh-plan, ldh-apu and ldh-music"
    );
    let mut problems = Vec::new();
    for krate in crates {
        let lib = krate.join("src/lib.rs");
        let source = fs::read_to_string(&lib)
            .unwrap_or_else(|_| panic!("{} is a library: src/lib.rs", krate.display()));
        let missing = lint_forbids_missing(&source);
        if !missing.is_empty() {
            problems.push(format!(
                "{}: #![forbid({})]",
                lib.display(),
                missing.join(", ")
            ));
        }
        for target in ["src/main.rs", "src/bin"] {
            if krate.join(target).exists() {
                problems.push(format!(
                    "{}: a core crate has no binary",
                    krate.join(target).display()
                ));
            }
        }
    }
    assert!(
        problems.is_empty(),
        "core crates forbid the I/O lints (design part 07 ▸ Portability):\n{}",
        problems.join("\n")
    );
}
