//! Songs, converted from their file's bytes by gbcli's own reader and blob
//! writer (the same two calls its `song` op makes): the blob is held to the
//! op in crates/ldh/tests/it/song_differential.rs; these are the refusals
//! and the shape, which need no gbcli.

use ldh_art::{ArtError, SongIn, convert_songs};

const TUNE: &str = include_str!("../../../ldh/tests/it/song/tune.song");

fn song(file: &str, bytes: &[u8]) -> SongIn {
    SongIn {
        name: "tune".into(),
        file: file.into(),
        bytes: bytes.to_vec(),
    }
}

#[test]
fn a_song_text_is_converted_to_its_asm_and_blob() {
    let made = convert_songs(&[song("assets/song/tune.song", TUNE.as_bytes())]).unwrap();
    assert_eq!(made.len(), 1);
    assert_eq!(made[0].name, "tune");
    assert!(!made[0].blob.is_empty(), "a packed blob");
    assert!(
        made[0]
            .asm
            .contains(ldh_ir::lir::Song::descriptor_of("tune").as_str()),
        "the asm's labels are scoped to the descriptor"
    );
}

#[test]
fn songs_come_back_in_the_order_given() {
    let a = song("a.song", TUNE.as_bytes());
    let mut b = song("b.song", TUNE.as_bytes());
    b.name = "other".into();
    let made = convert_songs(&[b, a]).unwrap();
    let names: Vec<_> = made.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["other", "tune"]);
}

#[test]
fn no_songs_make_none() {
    assert_eq!(convert_songs(&[]).unwrap(), Vec::new());
}

#[test]
fn a_song_that_wants_the_timer_is_refused_by_name() {
    let timed = TUNE.replace("ticks_per_row 6", "ticks_per_row 6\ntimer on 192");
    let e = convert_songs(&[song("assets/song/tune.song", timed.as_bytes())]).unwrap_err();
    assert!(
        matches!(&e, ArtError::SongTimer { song, file }
            if song == "tune" && file == "assets/song/tune.song"),
        "{e:?}"
    );
}

#[test]
fn a_file_of_neither_form_is_refused_with_the_readers_problem() {
    let e = convert_songs(&[song("music/tune.txt", b"la la la\n")]).unwrap_err();
    let ArtError::Song {
        song,
        file,
        why,
        remedy,
    } = e
    else {
        panic!("{e:?}")
    };
    assert_eq!((song.as_str(), file.as_str()), ("tune", "music/tune.txt"));
    assert!(why.starts_with("music/tune.txt"), "{why}");
    assert!(!remedy.is_empty());
}
