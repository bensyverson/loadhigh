//! Test setup for the cases that drive gbcli: finding the binary, reading a
//! frozen case, and running the interpreter on a fixtures/programs source.

use std::fs;
use std::path::{Path, PathBuf};

use ldh_interp::TraceShape;
use ldh_ir::{Input, Layout, TraceRecord};

pub fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// gbcli's binary: `LDH_GBCLI`, else a sibling checkout's debug build,
/// found by walking up from this crate (a worktree sits deeper than the
/// main checkout). Its release build is not taken: it was stale on
/// 2026-11-09 (project/gotchas.md).
pub fn gbcli() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("LDH_GBCLI") {
        return Some(PathBuf::from(p));
    }
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .map(|a| a.join("gbcli/target/debug/gbcli"))
        .find(|p| p.is_file())
}

/// The wall guard a pre-release sweep passes to gbcli: host time, not the
/// game's work, and a sweep that takes minutes on an idle machine has
/// tripped the default 60 s under load (leaf AWPVOP). gbcli's own remedy
/// is to raise it, to at most an hour; only the pre-release tests use this,
/// so a warm test still fails fast on a hang.
pub fn pre_release_wall_guard() -> gbcli_protocol::WallGuardSeconds {
    gbcli_protocol::WallGuardSeconds::new(gbcli_protocol::WallGuardSeconds::MAX)
        .expect("gbcli's maximum")
}

/// A fresh working folder for one test's run of one case, with its own
/// `.gbcli/` session store, so no other run's sessions are seen
/// (project/gotchas.md, 2026-11-07) and tests run in parallel.
pub fn workdir(test: &str, case: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("ldh-oracle")
        .join(test)
        .join(case);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join(".gbcli")).expect("the working folder");
    dir
}

/// One case of fixtures/traces: its program, input and layout.
pub struct Case {
    pub name: String,
    pub program: String,
    pub input: Input,
    pub layout: Layout,
}

pub fn case(name: &str) -> Case {
    let (c, disagrees) = case_and_verdict(name);
    assert_eq!(disagrees, None, "{name}: the spike's ROM must agree");
    c
}

/// The case, and its case.json's reason the spike's ROM disagrees when
/// `rom_agrees` is false.
pub fn case_and_verdict(name: &str) -> (Case, Option<String>) {
    let dir = repo().join("fixtures/traces").join(name);
    let read = |f: &str| fs::read_to_string(dir.join(f)).expect(f);
    let meta: serde_json::Value = serde_json::from_str(&read("case.json")).unwrap();
    let disagrees = (meta["rom_agrees"] != true).then(|| {
        meta["rom_disagrees"]
            .as_str()
            .unwrap_or("case.json gives no reason")
            .to_owned()
    });
    let c = Case {
        name: name.into(),
        program: meta["program"].as_str().unwrap().into(),
        input: Input::from_json(&read("input.json")).unwrap(),
        layout: Layout::from_json(&read("layout.json")).unwrap(),
    };
    (c, disagrees)
}

/// The interpreter's trace of `source` for the case, shaped by its layout
/// as ldh-interp's own fixture test shapes it.
pub fn interpret(c: &Case, source: &str) -> Vec<TraceRecord> {
    let file = format!("{}.ldh", c.program);
    let parse = ldh_syntax::check(&file, source);
    assert!(parse.errors().is_empty(), "{file}: {:?}", parse.errors());
    let files = [parse];
    let checked = ldh_check::check(&files);
    let errors: Vec<_> = checked
        .diagnostics
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| d.code)
        .collect();
    assert!(errors.is_empty(), "{file}: checker errors {errors:?}");
    let mut shape = TraceShape::from_layout(&c.layout);
    shape.lines = shape.display;
    ldh_interp::trace_shaped(&checked, &c.input, shape).expect("the interpreter runs it")
}

pub fn program_source(c: &Case) -> String {
    fs::read_to_string(
        repo()
            .join("fixtures/programs")
            .join(format!("{}.ldh", c.program)),
    )
    .unwrap()
}

/// `source` with `from` replaced by `to` exactly once.
pub fn mutate(source: &str, from: &str, to: &str) -> String {
    assert_eq!(
        source.matches(from).count(),
        1,
        "the mutation's site `{from}`"
    );
    source.replacen(from, to, 1)
}
