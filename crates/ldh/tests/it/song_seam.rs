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

/// Leaf T1IPp5: beside each song's source, the packed blob the Rust driver
/// (ldh-music) reads, for a player with no assembler: the song's speed first,
/// then offsets into the blob, and a song with no routine code.
#[test]
fn each_song_carries_the_packed_blob_beside_its_source() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli");
        return;
    };
    let d = game("blob", &[("assets/song/tune.song", TUNE)]);
    let songs = songs_of(&bin, &d, &src("song tune\n")).unwrap();
    let blob = &songs[0].blob;
    assert_eq!(blob[0], 6, "tune.song's ticks_per_row is the first byte");
    let song = ldh_music::Song::from_blob(blob).expect("a blob the driver reads");
    assert_eq!(song.ticks_per_row(), 6);
    assert_eq!(song.len(), blob.len());
}

/// D-SONG-SYMBOL's set (ldh-ir `Song::symbols_of`) is every symbol the
/// source gbcli writes exports: its `::` labels and its `EXPORT`s.
#[test]
fn a_songs_symbols_are_what_gbclis_source_exports() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli");
        return;
    };
    let d = game("symbols", &[("assets/song/tune.song", TUNE)]);
    let asm = asm_of(&bin, &d, "assets/song/tune.song", "song_tune");
    let mut exported: Vec<String> = Vec::new();
    for line in asm.lines() {
        let line = line.trim();
        if let Some(label) = line.strip_suffix("::") {
            exported.push(label.to_string());
        } else if let Some(names) = line.strip_prefix("EXPORT ") {
            exported.extend(names.split(',').map(|n| n.trim().to_string()));
        }
    }
    exported.sort();
    let mut ours = ldh_ir::lir::Song::symbols_of("tune").to_vec();
    ours.sort();
    assert_eq!(exported, ours, "{asm}");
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

/// Review rv245 F5 (leaf `954F04`): a song whose data passes one 16 KB
/// bank, which rgbasm stops as its section grows too big, is refused by
/// name with its size and a remedy, `build_failed` (exit 4), the same
/// with a mapper and under `rom: 32k`; it was the backend's `unsupported`
/// naming the program's scripts. A song that fits beside it still builds.
#[test]
fn a_song_past_one_bank_is_refused_by_name_on_either_layout() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli");
        return;
    };
    let big = crate::rv245_probes::big_song(120);
    for (name, manifest) in [
        ("big-mbc5", "game G { target: dmg, edition: 1 }"),
        ("big-32k", "game G { target: dmg, edition: 1, rom: 32k }"),
    ] {
        let src = format!("{manifest}\nsong tune\nsong big\n{SCENE}");
        let d = game(
            name,
            &[
                ("g.ldh", &src),
                ("assets/song/tune.song", TUNE),
                ("assets/song/big.song", &big),
            ],
        );
        let o = Command::new(env!("CARGO_BIN_EXE_ldh"))
            .args(["build", "g.ldh"])
            .current_dir(&d)
            .env("LDH_GBCLI", &bin)
            .output()
            .unwrap();
        let err = String::from_utf8_lossy(&o.stderr);
        assert_eq!(o.status.code(), Some(4), "{name}: {err}");
        assert!(
            err.contains(
                "ldh: build_failed: song big: its data takes 23,384 bytes, past the 16,384 one bank holds"
            ),
            "{name}: {err}"
        );
        assert!(err.contains("remedy: shorten song big"), "{name}: {err}");
        assert!(!err.contains("song tune"), "{name}: {err}");
    }
}
