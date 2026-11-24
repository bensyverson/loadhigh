//! Review rv102's probes of the build deadline's source count, red where
//! `build_sources` counts other sources than the gbcli `Serve::build`
//! talks to would assemble.

use std::fs;
use std::path::{Path, PathBuf};

use gbcli_protocol::BuildArgs;
use ldh_gbcli::build_sources;

fn touch(path: &Path) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, "").unwrap();
}

fn fresh(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("rv102")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// `Serve::start(binary, work, …)` runs `gbcli serve --dir work`, and
/// gbcli anchors its working directory there (gbcli crates/cli/src/lib.rs
/// ▸ `Env::anchored`, `cwd: self.cwd.join(dir)`), so a build's relative
/// `dir` (and a missing one, `.`) is `work`'s (crates/server/src/handle/
/// host.rs ▸ `resolve`, handle/build.rs ▸ `build`:
/// `host.resolve(args.dir…unwrap_or("."))`). `build_sources` reads it
/// against this process's working directory instead (its doc says
/// `serve` inherits it), so a project of 12 sources under `work/game`
/// is counted as 1 and its wait is 5 tool runs, not 17.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv102_a_relative_build_dir_is_counted_where_gbcli_serve_resolves_it() {
    let work = fresh("serve-dir");
    for i in 0..12 {
        touch(&work.join(format!("game/src/s{i}.asm")));
    }
    // Serve::start(gbcli, &work, None)?.build(args) would build
    // work/game: 12 sources and the images source.
    let args = BuildArgs {
        dir: Some("game".to_owned()),
        ..BuildArgs::default()
    };
    assert!(
        !Path::new("game").exists(),
        "the test process's own folder has no `game`"
    );
    assert_eq!(build_sources(&work, &args), 13);
}

/// gbcli dedups sources by path, not by the file they reach (gbcli
/// crates/build/src/project/layout.rs ▸ `of`: `sources.sort();
/// sources.dedup()` over the paths `asm_files` pushes, uncanonicalized),
/// so a source symlinked under a second name is assembled twice;
/// `build_sources` canonicalizes each file and counts it once.
#[cfg(unix)]
#[test]
fn rv102_a_source_linked_under_two_names_is_two_rgbasm_runs() {
    let dir = fresh("linked-file");
    touch(&dir.join("src/a.asm"));
    std::os::unix::fs::symlink(dir.join("src/a.asm"), dir.join("src/b.asm")).unwrap();
    let args = BuildArgs {
        dir: Some(dir.display().to_string()),
        ..BuildArgs::default()
    };
    // a.asm, b.asm, and the images source.
    assert_eq!(build_sources(&dir, &args), 3);
}
