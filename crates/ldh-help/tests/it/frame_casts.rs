//! `ldh help` says a sprite's frame casts to and from an integer (Ben's
//! ruling, 2026-11-24; leaf 95NWsc): the sentence an agent building a
//! frame picker from `ldh help` alone could not find.

use ldh_help::help;

fn text(words: &[&str]) -> String {
    let page = help(words).unwrap_or_else(|e| panic!("ldh help {words:?}: {e:?}"));
    page.text().split_whitespace().collect::<Vec<_>>().join(" ")
}

fn has(words: &[&str], needle: &str) {
    let t = text(words);
    assert!(
        t.contains(needle),
        "ldh help {words:?} lacks {needle:?}:\n{t}"
    );
}

#[test]
fn drawing_says_an_integer_casts_to_a_frame_and_back() {
    has(&["drawing"], "frame = k as hero");
    has(&["drawing"], "frame as u8");
    has(&["drawing"], "ldh run stops past the last");
    has(&["drawing"], "a sprite's name types its frames");
}

#[test]
fn types_says_a_sprites_name_is_its_frames_type() {
    has(&["types"], "k as hero");
    has(&["types"], "a sprite's frame only by as");
}

#[test]
fn drawing_says_a_frame_is_matched_by_its_index() {
    has(&["drawing"], "match f as u8");
}
