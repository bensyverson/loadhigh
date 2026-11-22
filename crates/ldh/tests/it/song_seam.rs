//! The song seam (leaf V8Ms61; project/2026-11-21-song-path.md ▸ Decisions
//! 1): each declared `song`'s file resolved by convention (`assets/song/
//! NAME.uge`, or song text as `NAME.song`) or by its `from`, and converted
//! by gbcli's `song` op to the RGBDS source `gbcli song --asm` writes, which
//! the build assembles as a source of its own; a missing file, a file of
//! neither form, and a song that wants the timer are refused by name. The
//! tests' song is `song/tune.song`, written for `gbcli song`; its `.uge`
//! is made from it by `gbcli song --uge`.

use std::path::{Path, PathBuf};
use std::process::Command;

use ldh_assets::AssetError;

use crate::rv102_probes::gbcli;

const TUNE: &str = include_str!("song/tune.song");

/// A game folder of its own, holding `files` (path, text).
fn game(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("song_seam")
        .join(name);
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join(".gbcli")).unwrap();
    for (path, text) in files {
        let p = d.join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }
    d
}

/// `gbcli ARGS` in `dir`, which must exit 0.
fn run_gbcli(bin: &Path, dir: &Path, args: &[&str]) {
    let o = Command::new(bin)
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(
        o.status.success(),
        "gbcli {args:?}: {}",
        String::from_utf8_lossy(&o.stderr)
    );
}

/// The source `gbcli song FILE --asm OUT --descriptor D` writes, for the
/// file at `path` in `dir`.
fn asm_of(bin: &Path, dir: &Path, path: &str, descriptor: &str) -> String {
    let out = dir.join("expected.asm");
    let out = out.to_str().unwrap();
    run_gbcli(
        bin,
        dir,
        &["song", path, "--asm", out, "--descriptor", descriptor],
    );
    std::fs::read_to_string(out).unwrap()
}

fn program(src: &str) -> ldh_ir::ast::Program {
    let parses = vec![ldh_syntax::check("g.ldh", src)];
    let checked = ldh_check::check(&parses);
    let errors: Vec<_> = checked
        .diagnostics
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .collect();
    assert!(errors.is_empty(), "{errors:?}");
    checked.runnable().expect("accepted").clone()
}

fn songs_of(bin: &Path, dir: &Path, src: &str) -> Result<Vec<ldh_ir::lir::SongArt>, AssetError> {
    ldh_assets::songs(bin, &program(src), dir, &dir.join("work"))
}

const SCENE: &str = "scene S {\n  loop { yield }\n}\nstart S\n";

fn src(decls: &str) -> String {
    format!("game G {{ target: dmg, edition: 1 }}\n{decls}{SCENE}")
}

#[test]
fn each_song_is_found_by_convention_or_from_and_converted_in_declaration_order() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli");
        return;
    };
    let d = game(
        "found",
        &[
            ("assets/song/tune.song", TUNE),
            ("music/boss.song", TUNE),
            ("text/theme.song", TUNE),
        ],
    );
    run_gbcli(
        &bin,
        &d,
        &["song", "text/theme.song", "--uge", "assets/song/theme.uge"],
    );
    let src = src("song tune\nsong theme\nsong boss from \"music/boss.song\"\n");
    let songs = songs_of(&bin, &d, &src).unwrap();
    let names: Vec<&str> = songs.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["tune", "theme", "boss"]);
    assert_eq!(
        songs[0].asm,
        asm_of(&bin, &d, "assets/song/tune.song", "song_tune")
    );
    assert_eq!(
        songs[1].asm,
        asm_of(&bin, &d, "assets/song/theme.uge", "song_theme")
    );
    assert_eq!(
        songs[2].asm,
        asm_of(&bin, &d, "music/boss.song", "song_boss")
    );
    assert_eq!(ldh_ir::lir::Song::descriptor_of("tune"), "song_tune");
}

#[test]
fn a_program_with_no_song_converts_none_and_starts_no_gbcli() {
    let d = game("none", &[]);
    let missing = d.join("no-such-gbcli");
    let songs = songs_of(&missing, &d, &src("")).unwrap();
    assert!(songs.is_empty());
}

#[test]
fn a_song_with_no_file_is_refused_naming_the_path_it_looked_for() {
    let d = game("missing", &[("assets/song/other.song", TUNE)]);
    let missing = d.join("no-such-gbcli");
    match songs_of(&missing, &d, &src("song tune\n")) {
        Err(AssetError::SongMissing { song, path }) => {
            assert_eq!(song, "tune");
            assert_eq!(path, "assets/song/tune.uge");
        }
        other => panic!("{other:?}"),
    }
    match songs_of(&missing, &d, &src("song tune from \"music/tune.uge\"\n")) {
        Err(AssetError::SongMissing { song, path }) => {
            assert_eq!((song.as_str(), path.as_str()), ("tune", "music/tune.uge"));
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn both_conventional_files_at_once_are_refused_as_ambiguous() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli");
        return;
    };
    let d = game("both", &[("assets/song/tune.song", TUNE)]);
    run_gbcli(
        &bin,
        &d,
        &[
            "song",
            "assets/song/tune.song",
            "--uge",
            "assets/song/tune.uge",
        ],
    );
    match songs_of(&bin, &d, &src("song tune\n")) {
        Err(AssetError::SongAmbiguous { song, paths }) => {
            assert_eq!(song, "tune");
            assert_eq!(paths, ["assets/song/tune.uge", "assets/song/tune.song"]);
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_file_of_neither_form_is_refused_with_gbclis_problem() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli");
        return;
    };
    let d = game("neither", &[("music/tune.txt", "la la la\n")]);
    match songs_of(&bin, &d, &src("song tune from \"music/tune.txt\"\n")) {
        Err(AssetError::SongUnreadable { song, path, .. }) => {
            assert_eq!((song.as_str(), path.as_str()), ("tune", "music/tune.txt"));
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_song_that_wants_the_timer_is_refused() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli");
        return;
    };
    let timed = TUNE.replace("ticks_per_row 6", "ticks_per_row 6\ntimer on 192");
    let d = game("timer", &[("assets/song/tune.song", &timed)]);
    match songs_of(&bin, &d, &src("song tune\n")) {
        Err(AssetError::SongTimer { song, path }) => {
            assert_eq!(
                (song.as_str(), path.as_str()),
                ("tune", "assets/song/tune.song")
            );
        }
        other => panic!("{other:?}"),
    }
}

/// `ldh build`'s refusals name the song, its file and the remedy.
#[test]
fn ldh_build_refuses_each_by_name_with_a_remedy() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli");
        return;
    };
    let timed = TUNE.replace("ticks_per_row 6", "ticks_per_row 6\ntimer on 192");
    /// A case: its folder, the song files it holds, and what the refusal
    /// must say.
    type Case<'a> = (&'a str, Vec<(&'a str, &'a str)>, &'a [&'a str]);
    let cases: [Case<'_>; 3] = [
        (
            "build-missing",
            vec![],
            &["song tune", "assets/song/tune.uge", "song tune from"],
        ),
        (
            "build-neither",
            vec![("assets/song/tune.song", "la la la\n")],
            &["song tune", "assets/song/tune.song", "gbcli help music"],
        ),
        (
            "build-timer",
            vec![("assets/song/tune.song", timed.as_str())],
            &["song tune", "timer", "timer off"],
        ),
    ];
    for (name, files, wants) in cases {
        let mut files = files;
        let src = src("song tune\n");
        files.push(("g.ldh", &src));
        let d = game(name, &files);
        let o = Command::new(env!("CARGO_BIN_EXE_ldh"))
            .args(["build", "g.ldh"])
            .current_dir(&d)
            .env("LDH_GBCLI", &bin)
            .output()
            .unwrap();
        let out = format!(
            "{}{}",
            String::from_utf8_lossy(&o.stdout),
            String::from_utf8_lossy(&o.stderr)
        );
        assert_eq!(o.status.code(), Some(4), "{name}: {out}");
        for want in wants {
            assert!(out.contains(want), "{name}: no `{want}` in {out}");
        }
        assert!(!d.join("build/g.gb").exists(), "{name}");
    }
}
