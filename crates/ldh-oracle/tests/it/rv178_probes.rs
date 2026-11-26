//! Review rv178 F2 (leaf ryxDOs): a stored text of under 128 glyphs is
//! drawn whole on both sides (question 862 (b)). ldh-gb text.rs ▸ format
//! used to stop a stored text before the cells the pieces after it take at
//! their widest, so a digit shown as one cell reserved three and a
//! literal run that fit the 128 was dropped. Names carry the `rv178-`
//! prefix: must_agree's work folder is shared by name.

use crate::rv114_probes::{must_agree, ticks};
use crate::text_cells::cell_differences;

/// `n` glyphs of upper-case letters, starting at letter `from`.
fn glyphs(n: usize, from: usize) -> String {
    (0..n)
        .map(|i| char::from(b'A' + ((from + i) % 26) as u8))
        .collect()
}

/// Both sides agree on the trace and on every drawn cell.
fn agree(name: &str, source: &str) {
    must_agree(name, source, &ticks(4));
    if let Some(d) = cell_differences(&format!("{name}-cells"), source, 4) {
        assert!(d.is_empty(), "{name}: {}", d.join("\n"));
    }
}

/// `t` is `s` (64 glyphs) and `extra` more, shown by `text` with the
/// template `show` at the screen's corner.
fn stored(game: &str, extra: usize, vars: &str, show: &str) -> String {
    format!(
        "game {game} {{ target: dmg, edition: 1 }}\n\
         var s: text = \"{s}\"\n\
         var t: text\n\
         {vars}\
         scene S {{\n  t = \"{{s}}{e}\"\n  text \"{show}\" at (0, 0)\n  loop {{ yield }}\n}}\n\
         start S\n",
        s = glyphs(64, 0),
        e = glyphs(extra, 3),
    )
}

/// The review's case: 127 glyphs, `{n}` showing one cell of the three it
/// can take; the ROM drew `s`'s 64 glyphs and the digit.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv178_a_stored_text_before_a_one_digit_hole_is_drawn_whole() {
    let src = stored("Rv178One", 62, "var n: u8 = 5\n", "{t}{n}");
    agree("rv178-one", &src);
}

/// Exactly 128 glyphs: a two-digit hole after 126.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv178_a_text_of_exactly_128_glyphs_is_drawn_whole() {
    let src = stored("Rv178Full", 62, "var n: u8 = 10\n", "{t}{n}");
    agree("rv178-full", &src);
}

/// Literal pieces before the stored text, and a `u16` hole after it (its
/// widest is five cells, it shows one).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv178_a_head_and_a_u16_tail_are_drawn_whole() {
    let src = stored("Rv178Head", 58, "var w: u16 = 7\n", "AB{t}{w}");
    agree("rv178-head", &src);
}

/// A literal after the stored text, the stored text filling what is left.
#[test]
fn rv178_a_literal_tail_is_drawn_whole() {
    let src = stored("Rv178Lit", 55, "", "{t}XYZ");
    agree("rv178-lit", &src);
}

/// Two stored texts and a digit: the first stored text's tail holds the
/// second.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv178_two_stored_texts_and_a_digit_are_drawn_whole() {
    let src = format!(
        "game Rv178Two {{ target: dmg, edition: 1 }}\n\
         var a: text = \"{a}\"\n\
         var b: text = \"{b}\"\n\
         var n: u8 = 5\n\
         scene S {{\n  text \"{{a}}{{b}}{{n}}\" at (0, 0)\n  loop {{ yield }}\n}}\n\
         start S\n",
        a = glyphs(63, 0),
        b = glyphs(63, 7),
    );
    agree("rv178-two", &src);
}

/// A name hole after the stored text, its widest name longer than the one
/// shown.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv178_a_name_tail_is_drawn_whole() {
    let src = format!(
        "game Rv178Name {{ target: dmg, edition: 1 }}\n\
         enum Big {{ b, {long} }}\n\
         var e: Big = .b\n\
         var t: text = \"{t}\"\n\
         scene S {{\n  text \"{{t}}{{e}}\" at (0, 0)\n  loop {{ yield }}\n}}\n\
         start S\n",
        long = glyphs(40, 1).to_lowercase(),
        t = glyphs(126, 0),
    );
    agree("rv178-name", &src);
}
