//! The programs whose emitted assembly the backend's tests read: every
//! fixture program, plain, marked and banked for measuring, and every
//! example game. Shared by the typed parse's round trip (sm83_corpus.rs)
//! and the byte-identity check (emitted_asm_hashes.rs).

use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

/// The sections whose register tracker fell back to loops off while the
/// corpora were built (ldh-gb track/walk.rs), by program.
static FALLBACKS: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// The LIR block labels from which the rows' code reads `B` or `C` before
/// writing it (ldh-gb track/contract.rs), by program.
static LABEL_READS: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Runs `f`, the emission of `name`, noting the sections that fell back
/// and the labels that read `B` or `C` first.
fn noting<R>(name: &str, f: impl FnOnce() -> R) -> R {
    let ((r, reads), got) = ldh_gb::track_fallbacks(|| ldh_gb::track_label_reads(f));
    let mut all = FALLBACKS.lock().expect("the fallbacks");
    all.extend(got.into_iter().map(|s| format!("{name}: {s}")));
    let mut all = LABEL_READS.lock().expect("the label reads");
    all.extend(reads.into_iter().map(|s| format!("{name}: {s}")));
    r
}

/// Every LIR block label of the fixture programs and example games from
/// which the rows' code reads `B` or `C` before writing it.
pub fn label_reads() -> Vec<String> {
    fixture_programs();
    example_games();
    LABEL_READS.lock().expect("the label reads").clone()
}

/// Every section of the fixture programs and example games whose register
/// tracker found no fixpoint with loops on and fell back to loops off.
pub fn fallbacks() -> Vec<String> {
    fixture_programs();
    example_games();
    FALLBACKS.lock().expect("the fallbacks").clone()
}

pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Every fixture program's emitted assembly, optimized as `ldh build`
/// optimizes it, as (name, assembly).
pub fn fixture_programs() -> &'static [(String, String)] {
    static ALL: OnceLock<Vec<(String, String)>> = OnceLock::new();
    ALL.get_or_init(build_fixture_programs)
}

fn build_fixture_programs() -> Vec<(String, String)> {
    let dir = root().join("fixtures/programs");
    let mut names: Vec<PathBuf> = std::fs::read_dir(dir)
        .expect("fixtures/programs")
        .map(|e| e.expect("an entry").path())
        .filter(|p| p.extension().is_some_and(|x| x == "ldh"))
        .collect();
    names.sort();
    let mut out = Vec::new();
    for path in names {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let source = std::fs::read_to_string(&path).expect("the program");
        let parses = vec![ldh_syntax::check(&name, &source)];
        let checked = ldh_check::check(&parses);
        let mut lir = ldh_lower::lower(&checked).unwrap_or_else(|e| panic!("{name}: {e}"));
        ldh_opt::optimize(&mut lir, &ldh_opt::Passes::all());
        for (how, asm) in [
            (
                "plain",
                noting(&name, || ldh_gb::emit(&lir)).map_err(|e| format!("{e:?}")),
            ),
            (
                "marked",
                noting(&name, || ldh_gb::emit_marked(&lir)).map_err(|e| format!("{e:?}")),
            ),
            (
                "measuring",
                noting(&name, || ldh_gb::emit_measuring(&lir))
                    .map(|b| b.asm)
                    .map_err(|e| format!("{e:?}")),
            ),
        ] {
            match asm {
                Ok(asm) => out.push((format!("{name} ({how})"), asm)),
                Err(e) => panic!("{name} ({how}): {e}"),
            }
        }
    }
    out
}

/// Every example game's emitted assembly, as `ldh build` makes it, by the
/// game's name relative to the repo; empty, saying so, without gbcli,
/// which converts the art a build needs.
/// Built once: art conversion shares a scratch folder per process, so two
/// tests converting at once would remove each other's files.
pub fn example_games() -> &'static [(String, String)] {
    static ALL: OnceLock<Vec<(String, String)>> = OnceLock::new();
    ALL.get_or_init(build_example_games)
}

fn build_example_games() -> Vec<(String, String)> {
    let Some(gbcli) = std::env::var_os("LDH_GBCLI").map(PathBuf::from) else {
        eprintln!("skipped the example games: no gbcli (set LDH_GBCLI)");
        return Vec::new();
    };
    let dir = root().join("examples");
    let mut games: Vec<PathBuf> = std::fs::read_dir(dir)
        .expect("the examples folder")
        .map(|e| e.expect("an entry").path())
        .filter(|p| {
            std::fs::read_dir(p).is_ok_and(|mut d| {
                d.any(|f| f.is_ok_and(|f| f.path().extension().is_some_and(|x| x == "ldh")))
            })
        })
        .collect();
    games.sort();
    let mut out = Vec::new();
    for game in games {
        // Relative to the test's working directory, the crate: section
        // names carry the path, which must not depend on where the repo is.
        let name = game.file_name().unwrap().to_string_lossy().into_owned();
        let at = format!("../../examples/{name}");
        let at = at.as_str();
        let loaded = ldh::game::load(at, None).unwrap_or_else(|e| panic!("{at}: {}", e.message));
        let checked =
            ldh::game::check(at, &loaded).unwrap_or_else(|e| panic!("{at}: {}", e.message));
        let (_, asm) = noting(at, || {
            ldh::build::lower_and_emit(&gbcli, at, &checked, &ldh_opt::Passes::all())
        })
        .unwrap_or_else(|e| panic!("{at}: {}", e.message));
        out.push((format!("examples/{name}"), asm));
    }
    out
}
