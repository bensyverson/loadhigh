//! L-WORD-WIDER-THAN-BOX and the box's font (issue j7SVev): a variable
//! font's box breaks by glyph widths, which the lint has not got, so no
//! word is measured at 8 px a glyph there. A text is judged by the boxes
//! of the scenes that run it, as W-TEXT-WRAPS judges it.

use crate::support::{GAME, with_code};

const WIDE_SAY: &str = "await say \"Llanfairpwllgwyngyll\"";

fn font_box(name: &str, font: &str, body: &str) -> String {
    format!("scene {name} {{\n  messages rows 4 at row 14 font {font}\n  {body}\n  wait 1\n}}\n")
}

/// How many L-WORD-WIDER-THAN-BOX `items` draw, beside a variable font
/// `talk` and a fixed one `big`.
fn wide_words(items: &str) -> usize {
    let src = format!(
        "{GAME}font talk variable from \"assets/fonts/talk.yaff\"\nfont big fixed from \"assets/fonts/big.yaff\"\n{items}start S\n"
    );
    with_code(&src, "L-WORD-WIDER-THAN-BOX").len()
}

#[test]
fn a_word_in_a_variable_fonts_box_is_not_measured() {
    assert_eq!(wide_words(&font_box("S", "talk", WIDE_SAY)), 0);
    assert_eq!(wide_words(&font_box("S", "big", WIDE_SAY)), 1);
}

#[test]
fn a_handlers_word_in_a_variable_fonts_box_is_not_measured() {
    let src = format!(
        "scene S {{\n  messages rows 4 at row 14 font talk\n  on press a {{\n    {WIDE_SAY}\n  }}\n  loop {{ yield }}\n}}\n"
    );
    assert_eq!(wide_words(&src), 0);
}

#[test]
fn a_tasks_word_is_judged_by_the_boxes_that_run_it() {
    let task = format!("task talker() {{\n  {WIDE_SAY}\n}}\n");
    let run = "await talker()";
    let only_variable = format!("{task}{}", font_box("S", "talk", run));
    assert_eq!(wide_words(&only_variable), 0);
    let only_fixed = format!("{task}{}", font_box("S", "big", run));
    assert_eq!(wide_words(&only_fixed), 1);
    // A scene with no box stops the run at a say.
    let unboxed = format!("{only_variable}scene T {{\n  {run}\n}}\n");
    assert_eq!(wide_words(&unboxed), 0);
    for [first, second] in [["talk", "big"], ["big", "talk"]] {
        let both = format!(
            "{task}{}{}",
            font_box("S", first, run),
            font_box("T", second, run)
        );
        assert_eq!(wide_words(&both), 1, "{first} first");
    }
    let never_run = format!("{task}{}", font_box("S", "talk", "wait 1"));
    assert_eq!(wide_words(&never_run), 1);
}

#[test]
fn an_actors_word_is_judged_by_the_boxes_that_hold_it() {
    let actor = format!("actor A 8x8 {{\n  {WIDE_SAY}\n  loop {{ yield }}\n}}\n");
    let spawn = "spawn A(pos: (0, 0))";
    let only_variable = format!("{actor}{}", font_box("S", "talk", spawn));
    assert_eq!(wide_words(&only_variable), 0);
    let both = format!("{only_variable}{}", font_box("T", "big", spawn));
    assert_eq!(wide_words(&both), 1);
}

/// Two says of one word are two texts: the fixed box's still warns.
#[test]
fn a_variable_boxs_silence_is_its_own_texts_alone() {
    let items = format!(
        "{}{}",
        font_box("S", "talk", WIDE_SAY),
        font_box("T", "big", WIDE_SAY)
    );
    assert_eq!(wide_words(&items), 1);
}

#[test]
fn a_word_in_a_scene_with_no_box_still_warns_beside_a_variable_one() {
    let items = format!(
        "{}scene T {{\n  {WIDE_SAY}\n  wait 1\n}}\n",
        font_box("S", "talk", "wait 1")
    );
    assert_eq!(wide_words(&items), 1);
}
