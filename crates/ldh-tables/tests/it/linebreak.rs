//! The line breaker against 05 ▸ Text and font ▸ Line breaking, Revision
//! 13: each worked example, the space rule, and the over-wide word.

use ldh_tables::{Line, Opportunity, opportunities, wrap};

fn chars(s: &str) -> Vec<char> {
    s.chars().collect()
}

/// Each opportunity as (end, resume).
fn ops(s: &str) -> Vec<(usize, usize)> {
    opportunities(&chars(s))
        .into_iter()
        .map(|Opportunity { end, resume }| (end, resume))
        .collect()
}

/// A fixed font: every glyph 8 px (05: "a fixed font's 8 px each").
fn fixed(_: char) -> u32 {
    8
}

/// Each line's text and whether it was forced.
fn lines(s: &str, glyphs: u32) -> Vec<(String, bool)> {
    let text = chars(s);
    wrap(&text, fixed, glyphs * 8)
        .into_iter()
        .map(|Line { start, end, forced }| (text[start..end].iter().collect(), forced))
        .collect()
}

fn ok(s: &str) -> (String, bool) {
    (s.to_owned(), false)
}

fn forced(s: &str) -> (String, bool) {
    (s.to_owned(), true)
}

#[test]
fn cjk_beside_other_breaks_in_either_order() {
    // `日本|Game`: and between the two kanji.
    assert_eq!(ops("\u{65e5}\u{672c}Game"), vec![(1, 1), (2, 2)]);
    assert_eq!(ops("Go\u{65e5}"), vec![(2, 2)]);
}

#[test]
fn a_dash_before_a_closing_character_is_no_break() {
    assert_eq!(ops("\u{2014}."), vec![]);
    assert_eq!(ops("\u{2014}a"), vec![(1, 1)], "the control: dash, other");
}

#[test]
fn latin_without_a_space_does_not_break() {
    for s in ["3.14", "a,b", "f(x)"] {
        assert_eq!(ops(s), vec![], "{s}");
    }
    assert_eq!(ops("3 14"), vec![(1, 2)], "the control: a space");
}

#[test]
fn a_dash_breaks_after_not_before() {
    assert_eq!(ops("well-known"), vec![(5, 5)]);
    assert_eq!(lines("well-known", 7), vec![ok("well-"), ok("known")]);
}

#[test]
fn a_space_after_an_opening_character_is_no_break() {
    assert_eq!(ops("( word"), vec![]);
    assert_eq!(ops("a word"), vec![(1, 2)], "the control");
}

#[test]
fn a_space_before_a_closing_or_dash_character_is_no_break() {
    assert_eq!(ops("word !"), vec![]);
    // The first space is before the dash; the second is after it.
    assert_eq!(ops("a - b"), vec![(3, 4)]);
}

#[test]
fn taking_a_space_drops_the_whole_run() {
    assert_eq!(ops("a b"), vec![(1, 2)]);
    assert_eq!(ops("a   b"), vec![(1, 4)]);
    assert_eq!(lines("aaaa   bbbb", 6), vec![ok("aaaa"), ok("bbbb")]);
}

#[test]
fn the_ideographic_space_is_a_space() {
    assert_eq!(ops("\u{65e5}\u{3000}\u{672c}"), vec![(1, 2)]);
}

#[test]
fn a_line_ends_at_the_last_opportunity_that_fits() {
    assert_eq!(
        lines("aaaa bbbb cccc", 10),
        vec![ok("aaaa bbbb"), ok("cccc")]
    );
    // Spaces not at a taken break are drawn, and count toward the width.
    assert_eq!(lines("a b c", 5), vec![ok("a b c")]);
    assert_eq!(lines("a b c", 4), vec![ok("a b"), ok("c")]);
}

#[test]
fn a_word_wider_than_the_box_breaks_after_the_last_glyph_that_fits() {
    let word = "a".repeat(25);
    assert_eq!(
        lines(&word, 20),
        vec![forced(&"a".repeat(20)), ok(&"a".repeat(5))]
    );
    // Whatever the tables say: here the next line starts with a closing
    // character.
    let s = format!("{}.", "a".repeat(19));
    assert_eq!(lines(&s, 19), vec![forced(&"a".repeat(19)), ok(".")]);
}

#[test]
fn an_opportunity_that_fits_wins_over_a_forced_break() {
    let s = format!("ab {}", "c".repeat(30));
    assert_eq!(
        lines(&s, 20),
        vec![ok("ab"), forced(&"c".repeat(20)), ok(&"c".repeat(10)),]
    );
}

#[test]
fn variable_widths_count_each_glyph() {
    // `i` 4 px, everything else 8: "iiii ab" is 16 + 8 + 16 = 40 px.
    let width = |c: char| if c == 'i' { 4 } else { 8 };
    let text = chars("iiii ab cd");
    let got: Vec<(usize, usize)> = wrap(&text, width, 40)
        .into_iter()
        .map(|l| (l.start, l.end))
        .collect();
    assert_eq!(got, vec![(0, 7), (8, 10)]);
}

#[test]
fn the_texts_edges() {
    assert_eq!(lines("", 20), vec![]);
    // Leading spaces have nothing before them: no opportunity, drawn.
    assert_eq!(ops("  a"), vec![]);
    // A trailing run is an opportunity that ends the text.
    assert_eq!(ops("a  "), vec![(1, 3)]);
    assert_eq!(lines("aaaa  ", 4), vec![ok("aaaa")]);
    assert_eq!(lines("aaaa  ", 6), vec![ok("aaaa  ")]);
}

/// Question 986: 18 kana fill a 144 px line exactly, so a full-width `！`
/// after them would start the next line; kinsoku keeps it on the line
/// before by breaking a kana earlier.
#[test]
fn a_full_width_exclamation_never_starts_a_line() {
    let text = "\u{3042}".repeat(18) + "\u{ff01}";
    let got = lines(&text, 18);
    assert!(
        got.iter().all(|(l, _)| !l.starts_with('\u{ff01}')),
        "{got:?}"
    );
}
