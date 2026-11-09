//! The line-breaking classes `say` and `dialog` wrap by (05 ▸ Text and
//! font ▸ Line breaking): a subset of UAX #14 with the minimal Japanese
//! kinsoku rule. This module classifies characters; how classes combine
//! into break opportunities is the wrapper's, which 05 states only in part.

/// A character's line-breaking class (05's table).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BreakClass {
    /// Never starts a line.
    Closing,
    /// Never ends a line.
    Opening,
    /// U+0020: a break opportunity, dropped at the line's end.
    Space,
    /// U+00A0, U+202F: never a break.
    NoBreakSpace,
    /// A break after, not before.
    Dash,
    /// Kana and kanji: a break between any two, unless the closing or
    /// opening rule forbids it.
    Cjk,
    /// Everything else: breaks only at spaces.
    Other,
}

/// The class of `c`.
pub fn break_class(c: char) -> BreakClass {
    // The small kana and `ー` lie inside the kana range; closing wins.
    if CLOSING.contains(&c) {
        BreakClass::Closing
    } else if OPENING.contains(&c) {
        BreakClass::Opening
    } else if c == ' ' {
        BreakClass::Space
    } else if matches!(c, '\u{a0}' | '\u{202f}') {
        BreakClass::NoBreakSpace
    } else if matches!(c, '-' | '\u{2013}' | '\u{2014}') {
        BreakClass::Dash
    } else if matches!(c, '\u{3040}'..='\u{30ff}' | '\u{4e00}'..='\u{9fff}') {
        BreakClass::Cjk
    } else {
        BreakClass::Other
    }
}

/// 05's closing row: Latin punctuation, CJK punctuation, the small kana
/// and the prolonged sound mark.
const CLOSING: &[char] = &[
    '.', ',', ';', ':', '!', '?', ')', ']', '\u{bb}', '\u{201d}', '\u{2019}', '\u{2026}', //
    '\u{3002}', '\u{3001}', '\u{300d}', '\u{300f}', '\u{ff09}', //
    '\u{3041}', '\u{3043}', '\u{3045}', '\u{3047}', '\u{3049}', '\u{3063}', '\u{3083}', '\u{3085}',
    '\u{3087}', '\u{308e}', //
    '\u{30a1}', '\u{30a3}', '\u{30a5}', '\u{30a7}', '\u{30a9}', '\u{30c3}', '\u{30e3}', '\u{30e5}',
    '\u{30e7}', '\u{30ee}', '\u{30f5}', '\u{30f6}', '\u{30fc}',
];

/// 05's opening row.
const OPENING: &[char] = &[
    '(', '[', '\u{ab}', '\u{201c}', '\u{2018}', '\u{bf}', '\u{a1}', '\u{300c}', '\u{300e}',
    '\u{ff08}',
];

#[cfg(test)]
mod tests {
    use super::*;

    /// Every character of `s` but the ASCII spaces that separate them.
    fn all(s: &str, class: BreakClass) {
        for c in s.chars().filter(|c| *c != ' ') {
            assert_eq!(break_class(c), class, "{c:?} U+{:04X}", c as u32);
        }
    }

    #[test]
    fn each_row_of_05s_table() {
        all(
            ". , ; : ! ? ) ] \u{bb} \u{201d} \u{2019} \u{2026} \u{3002} \u{3001} \u{300d} \u{300f} \u{ff09} \u{30fc}",
            BreakClass::Closing,
        );
        all(
            "\u{3041} \u{3043} \u{3045} \u{3047} \u{3049} \u{3063} \u{3083} \u{3085} \u{3087} \u{308e}",
            BreakClass::Closing,
        );
        all(
            "\u{30a1} \u{30a3} \u{30a5} \u{30a7} \u{30a9} \u{30c3} \u{30e3} \u{30e5} \u{30e7} \u{30ee} \u{30f5} \u{30f6}",
            BreakClass::Closing,
        );
        all(
            "( [ \u{ab} \u{201c} \u{2018} \u{bf} \u{a1} \u{300c} \u{300e} \u{ff08}",
            BreakClass::Opening,
        );
        assert_eq!(break_class(' '), BreakClass::Space);
        all("\u{a0}\u{202f}", BreakClass::NoBreakSpace);
        all("- \u{2013} \u{2014}", BreakClass::Dash);
        all(
            "\u{3040} \u{3042} \u{30a2} \u{30ff} \u{4e00} \u{9fff} \u{65e5}",
            BreakClass::Cjk,
        );
        all(
            "a Z 0 \u{e9} \u{3000} \u{ac00} \u{2015} ' \u{9}",
            BreakClass::Other,
        );
    }
}
