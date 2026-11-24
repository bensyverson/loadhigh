//! Leaf ld7Mtd: `ldh help tests` says what `expect within` returns on and
//! that the screen's reads trail the tick by the drain (07 ▸ `ldh test`,
//! Revision 1780), since a plain `expect shown(..)` after `expect within n:
//! done` fails while the text is still queued.

use ldh_help::help;

#[test]
fn the_tests_page_says_the_screen_trails_the_tick() {
    let page = help(&["tests"]).expect("the tests topic").text();
    let text = page.split_whitespace().collect::<Vec<_>>().join(" ");
    for phrase in [
        "expect within n: cond returns in the first tick where cond holds",
        "as the drain has landed it",
        "expect within 10: shown(\"X\")",
        "tick N took more than 120 frames on the ROM",
    ] {
        assert!(text.contains(phrase), "missing {phrase:?} in:\n{text}");
    }
}
