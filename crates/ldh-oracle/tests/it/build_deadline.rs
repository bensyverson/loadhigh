//! How long `Serve::build` waits for gbcli's answer: one tool run per
//! source gbcli assembles, plus two links (rgblink and rgbfix, and both
//! again on a bank spill), each bounded by gbcli's per-tool timeout and
//! its stderr grace (leaf `PLuUFZ`, review rv85 F6).

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use gbcli_protocol::BuildArgs;
use ldh_gbcli::{build_deadline, build_sources};

/// A fresh, empty project directory under the test target's scratch.
fn project(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("build_deadline")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn touch(path: &Path) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, "").unwrap();
}

fn args_for(dir: &Path, src: &[&str]) -> BuildArgs {
    BuildArgs {
        dir: Some(dir.display().to_string()),
        src: src.iter().map(|s| (*s).to_owned()).collect(),
        ..BuildArgs::default()
    }
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_the_deadline_is_121_s_a_tool_run_for_each_source_and_four_link_runs_plus_the_margin()
{
    // (1 + 4) × (120 s + 1 s) + 2 s
    assert_eq!(build_deadline(1), Duration::from_secs(607));
    assert_eq!(build_deadline(0), Duration::from_secs(4 * 121 + 2));
    assert_eq!(build_deadline(10), Duration::from_secs(14 * 121 + 2));
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_the_deadline_grows_by_one_tool_run_with_each_source() {
    for n in 0..40 {
        assert_eq!(
            build_deadline(n + 1) - build_deadline(n),
            Duration::from_secs(121),
            "{n} sources"
        );
    }
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_the_sources_are_every_asm_under_each_src_dir_each_song_and_the_images_source() {
    let dir = project("count");
    touch(&dir.join("src/main.asm"));
    touch(&dir.join("src/deep/er/b.asm"));
    touch(&dir.join("src/notes.txt"));
    touch(&dir.join("more/c.asm"));
    touch(&dir.join("include/hardware.inc"));
    touch(&dir.join("include/not_a_source.asm"));
    touch(&dir.join("assets/music/theme.song"));
    touch(&dir.join("assets/music/boss.uge"));
    touch(&dir.join("assets/music/readme.md"));
    touch(&dir.join("assets/music/nested/skipped.song"));
    // 3 .asm under src and more, 2 songs, 1 generated images source.
    assert_eq!(build_sources(&dir, &args_for(&dir, &["src", "more"])), 6);
    // `src` is the default source directory.
    assert_eq!(build_sources(&dir, &args_for(&dir, &[])), 5);
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_an_absolute_src_and_a_missing_one_are_counted_as_gbcli_reads_them() {
    let dir = project("absolute");
    let elsewhere = project("absolute-elsewhere");
    touch(&elsewhere.join("x.asm"));
    touch(&elsewhere.join("y.asm"));
    let abs = elsewhere.display().to_string();
    assert_eq!(build_sources(&dir, &args_for(&dir, &[&abs, "nope"])), 3);
}

#[cfg(unix)]
#[test]
fn a_directory_reached_twice_is_counted_once() {
    let dir = project("loop");
    touch(&dir.join("src/a.asm"));
    std::os::unix::fs::symlink(dir.join("src"), dir.join("src/again")).unwrap();
    assert_eq!(build_sources(&dir, &args_for(&dir, &["src", "src"])), 2);
}
