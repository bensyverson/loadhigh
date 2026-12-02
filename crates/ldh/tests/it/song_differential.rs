//! The pure song converter against gbcli (leaf YkNuS3): a game's songs
//! converted with no gbcli process (`ldh_assets::convert_songs_pure`, which
//! is ldh-art's `convert_songs` over gbcli's reader and blob writer linked
//! as a library) must equal what gbcli's `song` op returns with `packed:
//! true` (`ldh_assets::songs`): name, asm and blob, byte for byte, and a
//! refusal in the same words. gbcli is the oracle (07 ▸ Portability).
//!
//! The smoke (the shmup's one song text, one gbcli session) stays warm; the
//! rest are `prerelease_`: the rpg's two `.uge` files, every song under
//! `fixtures/music/`, and the refusals. They need gbcli (`LDH_GBCLI`, else
//! a sibling checkout's debug build); without one they say so and pass.

use std::fs;
use std::path::{Path, PathBuf};

use gbcli_protocol::{ErrorCode, SongArgs};
use ldh_gbcli::{HarnessError, Serve};
use ldh_ir::lir::{Song, SongArt};

use crate::rv102_probes::gbcli;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// A fresh working folder for gbcli's session in `case`.
fn scratch(case: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("song-differential")
        .join(case);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join(".gbcli")).unwrap();
    dir
}

/// The songs of the game at `path` from gbcli (native) and from the pure
/// converter, with the plan they were both made from.
fn both(binary: &Path, case: &str, game: &Path) -> (Vec<SongArt>, Vec<SongArt>) {
    let shown = game.display().to_string();
    let loaded = ldh::game::load(&shown, None).expect("the game loads");
    let checked = ldh::game::check(&shown, &loaded).expect("the game checks");
    let typed = checked.runnable().expect("an accepted program");
    let root = std::path::absolute(ldh::shot::root(&shown)).unwrap();
    let native = ldh_assets::songs(binary, typed, &root, &scratch(case)).expect("gbcli converts");
    let plan = ldh_assets::plan(typed, &root);
    let pure = ldh_assets::convert_songs_pure(&plan).expect("the pure converter converts");
    (native, pure)
}

fn assert_same(case: &str, native: &[SongArt], pure: &[SongArt]) {
    assert_eq!(
        native.iter().map(|s| &s.name).collect::<Vec<_>>(),
        pure.iter().map(|s| &s.name).collect::<Vec<_>>(),
        "{case}: the songs, in order"
    );
    for (want, got) in native.iter().zip(pure) {
        assert!(!want.blob.is_empty(), "{case}: gbcli's packed blob");
        assert_eq!(want.asm, got.asm, "{case}: `{}`'s asm", want.name);
        assert_eq!(want.blob, got.blob, "{case}: `{}`'s blob", want.name);
    }
}

#[test]
fn the_shmups_song_converts_as_gbcli_does() {
    let Some(binary) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let (native, pure) = both(&binary, "shmup", &repo().join("examples/shmup"));
    assert!(!native.is_empty(), "the shmup declares songs");
    assert_same("shmup", &native, &pure);
}

#[test]
#[ignore = "pre-release: the rpg's two .uge songs through gbcli"]
fn prerelease_the_rpgs_uge_songs_convert_as_gbcli_does() {
    let Some(binary) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let (native, pure) = both(&binary, "rpg", &repo().join("examples/rpg"));
    assert_eq!(native.len(), 2, "the rpg's two songs");
    assert_same("rpg", &native, &pure);
}

/// gbcli's `song` op on `path`, absolute, with a descriptor for `name`.
fn op(
    serve: &mut Serve,
    name: &str,
    path: &Path,
) -> Result<gbcli_protocol::SongAsm, Box<gbcli_protocol::ErrorBody>> {
    serve
        .song(SongArgs {
            path: path.display().to_string(),
            descriptor: Song::descriptor_of(name),
            packed: true,
        })
        .map_err(|e| match e {
            HarnessError::Gbcli { error, .. } => error,
            e => panic!("{e:?}"),
        })
}

/// The pure converter's answer to the file at `path`, shown as gbcli's path.
fn pure_of(name: &str, path: &Path) -> Result<SongArt, ldh_art::ArtError> {
    let song = ldh_art::SongIn {
        name: name.into(),
        file: path.display().to_string(),
        bytes: fs::read(path).unwrap(),
    };
    ldh_art::convert_songs(&[song]).map(|mut v| v.remove(0))
}

/// What both must say of the file at `path`: the same song, or the same
/// refusal in the same words.
fn same_verdict(serve: &mut Serve, name: &str, path: &Path) {
    let shown = path.display();
    match (op(serve, name, path), pure_of(name, path)) {
        (Ok(a), Ok(b)) => {
            assert_eq!(a.asm, b.asm, "{shown}: asm");
            assert_eq!(a.blob.expect("packed"), b.blob, "{shown}: blob");
            assert!(a.timer.is_none(), "{shown}: gbcli saw a timer");
        }
        (Ok(a), Err(ldh_art::ArtError::SongTimer { .. })) => {
            assert!(a.timer.is_some(), "{shown}: the pure converter saw a timer");
        }
        (Err(a), Err(ldh_art::ArtError::Song { why, remedy, .. })) => {
            assert_eq!(a.code, ErrorCode::SongUnreadable, "{shown}");
            assert_eq!(a.message, why, "{shown}: the words");
            assert_eq!(a.remedy, remedy, "{shown}: the remedy");
        }
        (a, b) => panic!("{shown}: gbcli {a:?} but the pure converter {b:?}"),
    }
}

/// Every song file under `fixtures/music/` and the examples.
fn song_files() -> Vec<PathBuf> {
    let mut out = Vec::new();
    for dir in [
        "fixtures/music",
        "examples/rpg/assets/song",
        "examples/shmup/assets/song",
    ] {
        for e in fs::read_dir(repo().join(dir)).unwrap() {
            let path = e.unwrap().path();
            if path.extension().is_some_and(|x| x == "song" || x == "uge") {
                out.push(std::path::absolute(path).unwrap());
            }
        }
    }
    out.sort();
    out
}

#[test]
#[ignore = "pre-release: every song file of the repo through one gbcli session"]
fn prerelease_every_song_file_converts_as_gbcli_does() {
    let Some(binary) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = scratch("every");
    let mut serve = Serve::start(&binary, &dir, None).expect("gbcli starts");
    let files = song_files();
    assert!(files.len() >= 5, "fixtures and examples: {files:?}");
    for file in &files {
        same_verdict(&mut serve, "tune", file);
    }
}

#[test]
#[ignore = "pre-release: refusals through gbcli"]
fn prerelease_a_timer_song_and_a_bad_file_are_refused_in_gbclis_words() {
    let Some(binary) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = scratch("refusals");
    let tune = fs::read_to_string(repo().join("crates/ldh/tests/it/song/tune.song")).unwrap();
    let write = |name: &str, bytes: &[u8]| {
        let path = dir.join(name);
        fs::write(&path, bytes).unwrap();
        std::path::absolute(path).unwrap()
    };
    let timed = write(
        "timed.song",
        tune.replace("ticks_per_row 6", "ticks_per_row 6\ntimer on 192")
            .as_bytes(),
    );
    let prose = write("prose.txt", b"la la la\n");
    // Song text with a mistake on a later line, and a `.uge` cut short
    // after its header.
    let bad_text = write(
        "bad.song",
        tune.replace("envelope 12", "envelop 12").as_bytes(),
    );
    let uge = write("cut.uge", &[b"UGE\x00".as_slice(), &[0xFF; 12]].concat());
    let mut serve = Serve::start(&binary, &dir, None).expect("gbcli starts");
    for file in [&timed, &prose, &bad_text, &uge] {
        same_verdict(&mut serve, "tune", file);
    }
    // The timer song is the one that gbcli reads and the pure path refuses.
    assert!(matches!(
        pure_of("tune", &timed),
        Err(ldh_art::ArtError::SongTimer { .. })
    ));
}
