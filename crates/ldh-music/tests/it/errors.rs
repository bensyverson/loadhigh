//! What the port refuses, and says so by name: a song whose `6xy` routine
//! holds code, a blob that is no song, and the two things the ROM's driver
//! leaves undefined (an effect a subpattern cannot run, a note past the
//! table).

use ldh_music::{Driver, Fault, Song, SongError};

use crate::support::{Builder, NO_NOTE, duty, fx, note};

#[test]
fn a_song_whose_6xy_routine_holds_code_is_refused_by_routine() {
    let mut b = Builder::new();
    b.routines[3] = vec![0x3E, 0x01]; // ld a, 1
    let err = Song::from_blob(&b.blob()).unwrap_err();
    assert_eq!(err, SongError::Routine { index: 3 });
    let said = err.to_string();
    assert!(said.contains("6xy routine 3"), "{said}");
    assert!(said.contains("Z80"), "{said}");
}

#[test]
fn a_song_whose_routines_are_all_empty_plays_and_6xy_does_nothing() {
    let b = Builder::new().at(0, 0, note(0, 1)).at(1, 0, fx(0x603));
    let mut d = Driver::new(Song::from_blob(&b.blob()).unwrap());
    let w = d.tick(0).unwrap();
    assert_eq!(w.len(), 5, "pulse one's note, and nothing for 6xy: {w:x?}");
}

#[test]
fn a_blob_shorter_than_its_descriptor_is_refused() {
    assert_eq!(
        Song::from_blob(&[6; 20]).unwrap_err(),
        SongError::TooShort { len: 20 }
    );
}

#[test]
fn a_descriptor_pointer_past_the_blob_is_refused_by_field() {
    let mut blob = Builder::new().blob();
    blob[3..5].copy_from_slice(&0x7000u16.to_le_bytes());
    let err = Song::from_blob(&blob).unwrap_err();
    assert!(
        matches!(
            err,
            SongError::Pointer {
                field: "order 1",
                to: 0x7000,
                ..
            }
        ),
        "{err:?}"
    );
    assert!(err.to_string().contains("order 1"), "{err}");
}

/// A song whose instrument 1 runs `row` of a subpattern at tick 0.
fn subpattern_song(row: crate::support::Cell) -> Builder {
    let mut b = Builder::new().at(0, 0, note(0, 1));
    let mut ins = duty();
    ins.subpattern = Some(0);
    b.duty = vec![ins];
    b.subpatterns = vec![vec![(0, row)]];
    b
}

#[test]
fn a_tone_portamento_in_a_subpattern_is_a_fault() {
    let b = subpattern_song(fx(0x305));
    let mut d = Driver::new(b.song());
    assert_eq!(
        d.tick(0),
        Err(Fault::SubpatternEffect {
            channel: 0,
            effect: 3
        })
    );
}

#[test]
fn a_note_delay_in_a_subpattern_is_a_fault() {
    let b = subpattern_song(fx(0x702));
    let mut d = Driver::new(b.song());
    assert_eq!(
        d.tick(0),
        Err(Fault::SubpatternEffect {
            channel: 0,
            effect: 7
        })
    );
}

#[test]
fn the_other_effects_run_in_a_subpattern() {
    // Pan (8xy) acts on every tick from a subpattern, with no tick-0 test.
    let b = subpattern_song(fx(0x8F0));
    let mut d = Driver::new(b.song());
    assert!(d.tick(0).unwrap().contains(&(0xFF25, 0xF0)));
}

/// Channel 1 on note 70, its subpattern's first row five semitones up.
fn past_the_table() -> Builder {
    let mut b = subpattern_song(note(36 + 5, 0));
    b.patterns[0] = vec![(0, note(70, 1))];
    b
}

#[test]
fn a_note_past_the_table_is_a_fault_naming_it() {
    let mut d = Driver::new(past_the_table().song());
    let fault = d.tick(0).unwrap_err();
    assert_eq!(
        fault,
        Fault::NoteOutOfTable {
            channel: 0,
            note: 75
        }
    );
    assert!(fault.to_string().contains("note 75"), "{fault}");
}

#[test]
fn a_note_past_the_table_reads_the_bytes_the_host_says_follow_it() {
    let mut d = Driver::new(past_the_table().song());
    // Note 75's word is at byte 150 of the table, 6 bytes into the tail.
    let mut tail = [0u8; 112];
    tail[6] = 0x34;
    tail[7] = 0x02;
    d.set_table_tail(&tail);
    let w = d.tick(0).unwrap();
    assert_eq!(&w[w.len() - 2..], [(0xFF13, 0x34), (0xFF14, 0x02)]);
}

#[test]
fn a_cell_with_no_note_never_looks_a_note_up() {
    let b = Builder::new().at(0, 0, note(NO_NOTE, 1));
    let mut d = Driver::new(b.song());
    assert!(d.tick(0).unwrap().is_empty());
}

#[test]
fn a_6xy_on_a_row_with_a_note_still_plays_the_note() {
    let b = Builder::new().at(
        0,
        0,
        crate::support::Cell {
            effect: 0x603,
            ..note(0, 1)
        },
    );
    let mut d = Driver::new(b.song());
    assert_eq!(d.tick(0).unwrap().len(), 5);
}
