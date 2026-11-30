//! The help gaps two example-building agents hit (leaves ZRcQr2 groups A
//! and D, OESdXA): each is a sentence an agent working from `ldh help`
//! alone could not find. A page's text is squashed to one spaced line so a
//! wrapped sentence still matches.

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
fn scripts_shows_the_unconditional_bounded_loop() {
    has(&["scripts"], "while true max N");
}

#[test]
fn scripts_says_a_constant_is_a_top_level_let() {
    has(&["scripts"], "const is not a declaration");
    has(&["scripts"], "let NAME: T = value");
}

#[test]
fn pixels_is_a_topic_that_documents_the_format() {
    let t = text(&["pixels"]);
    for needle in [
        "format gbcli-pixels 1",
        "size W H",
        "color . clear",
        "rows X Y",
        "left to right",
        "gbcli pixels",
        "gbcli help pixels",
    ] {
        assert!(t.contains(needle), "ldh help pixels lacks {needle:?}:\n{t}");
    }
}

#[test]
fn drawing_points_at_the_pixels_page_and_gbcli() {
    has(&["drawing"], "ldh help pixels");
}

#[test]
fn canvas_states_the_usable_tiles_and_the_shared_limit() {
    has(&["canvas"], "128 by 96 pixels is 192 tiles");
    has(&["canvas"], "places every canvas, blitted or not");
}

#[test]
fn canvas_states_the_run_needs_gbcli_for_stamps() {
    has(&["canvas"], "ldh run needs gbcli");
}

#[test]
fn canvas_says_how_to_look_at_it() {
    has(&["canvas"], "ldh run --on rom --shot");
}

#[test]
fn saving_says_what_ties_a_save_to_a_build() {
    for needle in [
        "each var's name and type",
        "game renamed, vars reordered all restored",
        "var renamed, or type changed skipped",
        "var added keeps its value",
        "var removed its record is ignored",
        "restore is true even when every var is skipped",
        // type_form spells fields, members and maps in order.
        "a field or a member is renamed, added, removed or reordered",
        "a map is added, removed, renamed or reordered",
        "The next save writes only this build's vars",
        "empties every other slot",
        "Nothing in a .sav says which game wrote it",
    ] {
        has(&["saving"], needle);
    }
}

/// A restore maps a saved text's codes through the loading build's glyphs
/// (leaf `sB5wwj`; ldh-ir sav.rs, ldh-gb saves.asm).
#[test]
fn saving_says_a_restored_text_can_lose_characters() {
    has(
        &["saving"],
        "A saved text restores a blank for each character the loading build's texts never show",
    );
}

#[test]
fn the_cartridge_title_is_documented() {
    for words in [&["hardware"][..], &["build"][..]] {
        has(words, "title:");
        has(words, "15");
        has(words, "name uppercased");
    }
}

#[test]
fn build_names_the_default_rom() {
    has(&["build"], "F/build/F.gb");
    has(&["build"], "D/build/x.gb");
    has(&["build"], "never for the game declaration's name");
}

#[test]
fn saving_has_cost_lines() {
    has(&["saving"], "Cost:");
    has(&["saving"], "save is about 2,900 M-cycles");
    has(&["saving"], "has_save stays about 700");
    has(&["saving"], "ldh measure --keys-file keys.txt");
}

#[test]
fn hardware_warns_a_variable_shift_is_a_loop() {
    has(
        &["hardware"],
        "shift by a variable count runs one bit a pass",
    );
}

#[test]
fn numbers_states_the_fx_ceiling_for_a_reciprocal() {
    has(&["numbers"], "256 / cos");
}

#[test]
fn hardware_points_at_the_top_routines() {
    has(&["hardware"], "costliest routines");
}

#[test]
fn run_page_documents_on_rom() {
    has(&["run"], "--on rom");
    has(&["run"], "--on rom --shot");
}

#[test]
fn run_page_says_stamps_need_gbcli() {
    has(&["run"], "stamps a sprite onto a canvas");
}

#[test]
fn measure_page_shows_a_keys_file_in_use() {
    has(&["measure"], "ldh measure . --keys-file keys.txt");
}

#[test]
fn measure_page_points_at_the_top_routines() {
    has(&["measure"], "costliest routines");
    has(&["measure"], "keys.txt");
}

#[test]
fn build_page_says_where_the_folder_is_ignored() {
    has(&["build"], "build/.gitignore");
}
