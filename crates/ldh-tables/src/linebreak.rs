//! The line-breaking classes `say` and `dialog` wrap by (05 ▸ Text and
//! font ▸ Line breaking): a subset of UAX #14 with the minimal Japanese
//! kinsoku rule. This module classifies characters and says which pairs
//! break (05 Revision 13); `wrap` finds a text's breaks with it.

/// A character's line-breaking class (05's table).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BreakClass {
    /// Never starts a line.
    Closing,
    /// Never ends a line.
    Opening,
    /// U+0020 and U+3000: a break opportunity, dropped at the line's end.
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
    } else if matches!(c, ' ' | '\u{3000}') {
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

/// What stands between two non-space characters at a candidate break.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Gap {
    /// Nothing: the pair table decides.
    Adjacent,
    /// A run of one or more `space` characters: the space rule decides.
    Spaces,
}

/// The pair table's rows and columns, in order: every class but `space`,
/// which is a gap rather than a side.
pub const PAIR_CLASSES: [BreakClass; 6] = [
    BreakClass::Closing,
    BreakClass::Opening,
    BreakClass::NoBreakSpace,
    BreakClass::Dash,
    BreakClass::Cjk,
    BreakClass::Other,
];

/// 05's pair table, row the character before and column the one after, in
/// [`PAIR_CLASSES`]' order; true is a break opportunity. The compiler
/// emits it for the ROM's wrapper from here.
pub const PAIR_TABLE: [[bool; 6]; 6] = {
    const B: bool = true;
    const N: bool = false;
    [
        [N, B, N, N, B, N], // closing
        [N, N, N, N, N, N], // opening
        [N, N, N, N, N, N], // no-break space
        [N, B, N, N, B, B], // dash
        [N, B, N, N, B, B], // CJK
        [N, N, N, N, B, N], // other
    ]
};

impl BreakClass {
    /// The class's row and column in [`PAIR_TABLE`]; None for `space`.
    pub const fn pair_index(self) -> Option<usize> {
        match self {
            BreakClass::Closing => Some(0),
            BreakClass::Opening => Some(1),
            BreakClass::NoBreakSpace => Some(2),
            BreakClass::Dash => Some(3),
            BreakClass::Cjk => Some(4),
            BreakClass::Other => Some(5),
            BreakClass::Space => None,
        }
    }
}

/// Whether a line may end between a character of class `before` and one of
/// class `after` with `gap` between them (05 ▸ How classes combine): the
/// pair table when they touch; across spaces, a break unless `before` is
/// opening or `after` is closing or dash, whatever the table says. A
/// `space` on either side is never a break: spaces are the gap.
pub const fn break_allowed(before: BreakClass, gap: Gap, after: BreakClass) -> bool {
    let (Some(row), Some(col)) = (before.pair_index(), after.pair_index()) else {
        return false;
    };
    match gap {
        Gap::Adjacent => PAIR_TABLE[row][col],
        Gap::Spaces => {
            !matches!(before, BreakClass::Opening)
                && !matches!(after, BreakClass::Closing | BreakClass::Dash)
        }
    }
}

/// 05's closing row: Latin punctuation, CJK punctuation, the small kana
/// and the prolonged sound mark.
const CLOSING: &[char] = &[
    '.', ',', ';', ':', '!', '?', ')', ']', '\u{bb}', '\u{201d}', '\u{2019}', '\u{2026}', //
    '\u{3002}', '\u{3001}', '\u{300d}', '\u{300f}', '\u{ff09}', //
    '\u{ff01}', '\u{ff1f}', '\u{ff0c}', '\u{ff0e}', '\u{ff1a}', '\u{ff1b}', //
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
