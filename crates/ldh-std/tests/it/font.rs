//! The built-in font (ldh-std font.rs): printable ASCII, every glyph drawn,
//! none blank but the space, none twinned, and a gap designed in.

use std::collections::HashSet;

use ldh_std::font::{self, glyphs, rows};

#[test]
fn it_holds_printable_ascii_and_the_two_marks_the_language_draws() {
    let chars: Vec<char> = glyphs().map(|(c, _)| c).collect();
    let mut want: Vec<char> = (0x20u8..=0x7E).map(char::from).collect();
    want.extend(['\u{25BC}', '\u{25B6}']);
    assert_eq!(chars, want);
    assert!(font::has('\u{25BC}') && font::has('\u{25B6}'));
    assert!(!font::has('\u{2665}'));
    assert_eq!(rows('\u{7f}'), None);
    assert_eq!(rows('\u{1f}'), None);
    assert_eq!(rows('\u{e9}'), None);
    assert_eq!(rows('\u{3042}'), None);
}

#[test]
fn only_the_space_is_blank() {
    assert_eq!(rows(' '), Some([0; 8]));
    for (c, r) in glyphs().filter(|(c, _)| *c != ' ') {
        assert!(r.iter().any(|&b| b != 0), "{c:?} has no ink");
    }
}

#[test]
fn no_two_glyphs_are_alike() {
    let mut seen = HashSet::new();
    for (c, r) in glyphs() {
        assert!(seen.insert(r), "{c:?} repeats an earlier glyph");
    }
}

#[test]
fn every_glyph_leaves_its_two_right_columns_blank() {
    for (c, r) in glyphs() {
        assert!(
            r.iter().all(|&b| b & 0b11 == 0),
            "{c:?} inks a gap column: {r:?}"
        );
    }
}

#[test]
fn capitals_and_digits_keep_the_row_below_the_baseline_blank() {
    for c in ('A'..='Z').chain('0'..='9') {
        assert_eq!(rows(c).unwrap()[7], 0, "{c:?} reaches row 7");
    }
}

#[test]
fn a_known_glyph_reads_as_drawn() {
    let a = rows('A').unwrap();
    assert_eq!(
        a,
        [
            0b0111_0000,
            0b1000_1000,
            0b1000_1000,
            0b1111_1000,
            0b1000_1000,
            0b1000_1000,
            0b1000_1000,
            0
        ]
    );
    assert_eq!(font::NAME, "built-in");
}

#[test]
fn descenders_reach_row_seven_and_other_lowercase_does_not() {
    for c in 'a'..='z' {
        let low = rows(c).unwrap()[7] != 0;
        assert_eq!(low, "gjpqy".contains(c), "{c:?}");
    }
}
