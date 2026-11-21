//! Helpers shared by the formatter's tests.

use std::path::{Path, PathBuf};

use ldh_fmt::{FmtError, format};

/// The canonical form of `src`; panics if the formatter refuses it.
pub fn fmt(src: &str) -> String {
    match format("t.ldh", src) {
        Ok(out) => out,
        Err(FmtError::Diagnostics(d)) => panic!("refused: {d:#?}\n--- source ---\n{src}"),
        Err(FmtError::Internal(why)) => panic!("internal: {why}\n--- source ---\n{src}"),
    }
}

/// `input` formats to `expected`, and `expected` is its own canonical form.
#[track_caller]
pub fn assert_fmt(input: &str, expected: &str) {
    let out = fmt(input);
    assert_eq!(
        out, expected,
        "\n--- got ---\n{out}--- want ---\n{expected}"
    );
    let again = fmt(&out);
    assert_eq!(again, out, "not idempotent:\n--- second ---\n{again}");
}

/// `src` is already canonical.
#[track_caller]
pub fn assert_canonical(src: &str) {
    assert_fmt(src, src);
}

/// The repository root.
pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Every `.ldh` file directly in `dir` (relative to the root), sorted.
pub fn ldh_files(dir: &str) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = std::fs::read_dir(root().join(dir))
        .unwrap_or_else(|e| panic!("{dir}: {e}"))
        .map(|e| e.expect("a readable entry").path())
        .filter(|p| p.extension().is_some_and(|x| x == "ldh"))
        .collect();
    out.sort();
    out
}

/// The example games: the four reference games of spike S4, the English
/// and Japanese adventure and the music app, the programs the stage gates
/// run on both executors.
pub const EXAMPLE_GAMES: &[&str] = &[
    "examples/pong/pong.ldh",
    "examples/platformer/platformer.ldh",
    "examples/sokoban/sokoban.ldh",
    "examples/scroller/scroller.ldh",
    "examples/adventure/adventure.ldh",
    "crates/ldh-interp/tests/it/music_app/music.ldh",
];
