//! Test setup for the cases that drive gbcli: finding the binary, building
//! a spike's ROM through gbcli's `build` op, and running the interpreter
//! on a fixtures/programs source.

use std::fs;
use std::path::{Path, PathBuf};

use gbcli_protocol::{BuildArgs, ErrorCode};
use ldh_interp::TraceShape;
use ldh_ir::{Input, Layout, TraceRecord};
use ldh_oracle::gbcli::{HarnessError, Serve};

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

/// One case of fixtures/traces: its program, input, layout and ROM.
pub struct Case {
    pub name: String,
    pub program: String,
    pub input: Input,
    pub layout: Layout,
    /// `spikes/<spike>/rom/<name>`, the ROM's source folder.
    pub rom: String,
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
        rom: meta["rom"].as_str().unwrap().into(),
    };
    (c, disagrees)
}

/// Copies the folder `from` to `to`, files and subfolders.
fn copy_dir(from: &Path, to: &Path) {
    fs::create_dir_all(to).expect("a copy's folder");
    for entry in fs::read_dir(from).expect("a folder to copy") {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).expect("a file to copy");
        }
    }
}

/// Builds the case's spike ROM into `work` as the spike's own script does
/// (spikes/s1 as `pong_oracle.py`, spikes/s2 as `run_all.py`, spikes/s7 as
/// `s7.py` and `spikes/s2/plat_oracle.py`), through
/// gbcli's `build` op; None when RGBDS is missing, so the caller skips.
/// It builds a copy of the sources under `work`: gbcli writes object files
/// under the project's build/ whatever `out` says (gotchas, 2026-11-07),
/// which parallel builds of one spike would otherwise share.
pub fn build_rom(bin: &Path, work: &Path, c: &Case) -> Option<PathBuf> {
    let (spike, src) = c.rom.split_once("/rom/").expect("spikes/<s>/rom/<name>");
    let siblings: &[&str] = match spike {
        "spikes/s1" => &["s3"],
        "spikes/s2" => &["s1"],
        "spikes/s7" => &["s1", "s3"],
        other => panic!("{}: no build recipe for {other}", c.name),
    };
    let spike_name = spike.strip_prefix("spikes/").expect("spikes/<s>");
    let sources = work.join("spikes");
    let project = sources.join(spike_name);
    let original = repo().join(spike);
    copy_dir(&original.join("include"), &project.join("include"));
    copy_dir(
        &original.join("rom").join(src),
        &project.join("rom").join(src),
    );
    for sibling in siblings {
        copy_dir(
            &repo().join("spikes").join(sibling).join("include"),
            &sources.join(sibling).join("include"),
        );
    }
    let rom = work.join(format!("{}.gb", c.name));
    let mut serve = Serve::start(bin, work, None).expect("gbcli serve, its protocol checked");
    let built = serve.build(BuildArgs {
        dir: Some(project.display().to_string()),
        src: vec![format!("rom/{src}")],
        include: std::iter::once("include".to_owned())
            .chain(siblings.iter().map(|s| format!("../{s}/include")))
            .collect(),
        out: Some(rom.display().to_string()),
        ..BuildArgs::default()
    });
    match built {
        Ok(_) => Some(rom),
        Err(HarnessError::Gbcli { error, .. }) if error.code == ErrorCode::ToolchainMissing => {
            eprintln!("skipped {}: gbcli has no RGBDS: {}", c.name, error.message);
            None
        }
        Err(e) => panic!("{}: building {}: {e}", c.name, c.rom),
    }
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
