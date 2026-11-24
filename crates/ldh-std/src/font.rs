//! The built-in game font: a fixed 8 by 8 font that a program draws in when
//! its `game` names no `font:` (04 ▸ Which font; 09 ▸ The built-in font).
//! It holds printable ASCII, 0x20 to 0x7E, and the two marks the language
//! itself draws, ▼ (`say`'s wait for A) and ▶ (`menu`'s cursor).
//!
//! The glyphs are original to this project, drawn by hand for it (they are
//! not copied or converted from any other font): `font/builtin.txt` holds
//! them as pictures, `#` ink and `.` paper. Capitals and digits are 7 rows
//! tall (rows 0 to 6) and 5 columns wide; lowercase letters sit on the same
//! baseline with a 5-row x-height (rows 2 to 6), and the descenders of g,
//! j, p, q and y reach row 7. Every ASCII glyph leaves its right 2 or more
//! columns blank, so a line of text always has a gap of at least 2 pixels
//! between letters, and capitals and digits leave row 7 blank.
//!
//! Each glyph is [`Rows`]: row 0 first, bit 7 the leftmost pixel, a set bit
//! ink, as gbcli's `FontGlyph::rows` holds a converted font's.

/// A glyph's 8 rows, row 0 first, bit 7 the leftmost pixel.
pub type Rows = [u8; 8];

/// The name a diagnostic or a listing gives the built-in font.
pub const NAME: &str = "built-in";

/// The first character of the ASCII run.
pub const FIRST: char = ' ';
/// The last character of the ASCII run.
pub const LAST: char = '~';

/// The marks after the ASCII run, in the order the file draws them.
const MARKS: [char; 2] = ['\u{25BC}', '\u{25B6}'];

const ASCII: usize = (LAST as usize) - (FIRST as usize) + 1;
const COUNT: usize = ASCII + MARKS.len();

const SOURCE: &str = include_str!("../font/builtin.txt");

static TABLE: [Rows; COUNT] = parse(SOURCE);

/// Whether the built-in font draws `c`.
pub fn has(c: char) -> bool {
    rows(c).is_some()
}

/// The rows of `c`'s glyph; None for a character the font lacks. The space
/// is blank, as a glyph.
pub fn rows(c: char) -> Option<Rows> {
    if let Some(n) = (c as usize).checked_sub(FIRST as usize)
        && n < ASCII
    {
        return Some(TABLE[n]);
    }
    MARKS.iter().position(|&m| m == c).map(|i| TABLE[ASCII + i])
}

/// Every glyph, with its character: ASCII in code order, then the marks.
pub fn glyphs() -> impl Iterator<Item = (char, Rows)> {
    let ascii = (0..ASCII).map(|i| ((FIRST as u8 + i as u8) as char, TABLE[i]));
    ascii.chain(
        MARKS
            .iter()
            .enumerate()
            .map(|(i, &m)| (m, TABLE[ASCII + i])),
    )
}

/// Reads the blocks of `font/builtin.txt`: a header line (the character,
/// `SPACE`, or `U+` and 4 hex digits), 8 rows of 8 characters, and a blank
/// line between blocks.
const fn parse(src: &str) -> [Rows; COUNT] {
    let b = src.as_bytes();
    let mut out = [[0u8; 8]; COUNT];
    let mut at = 0;
    let mut n = 0;
    while n < COUNT {
        let want: u32 = if n < ASCII {
            FIRST as u32 + n as u32
        } else {
            MARKS[n - ASCII] as u32
        };
        // The header: the character itself, SPACE, or U+XXXX.
        if want == 0x20 {
            assert!(b[at] == b'S' && b[at + 5] == b'\n', "header SPACE");
            at += 6;
        } else if want < 0x7F {
            assert!(
                b[at] as u32 == want && b[at + 1] == b'\n',
                "header out of order"
            );
            at += 2;
        } else {
            assert!(b[at] == b'U' && b[at + 1] == b'+', "header U+XXXX");
            let mut v = 0u32;
            let mut i = 0;
            while i < 4 {
                let d = b[at + 2 + i];
                v = v * 16
                    + match d {
                        b'0'..=b'9' => (d - b'0') as u32,
                        b'A'..=b'F' => (d - b'A') as u32 + 10,
                        _ => panic!("upper-case hex"),
                    };
                i += 1;
            }
            assert!(v == want && b[at + 6] == b'\n', "header out of order");
            at += 7;
        }
        let mut row = 0;
        while row < 8 {
            let mut bits = 0u8;
            let mut col = 0;
            while col < 8 {
                match b[at + col] {
                    b'#' => bits |= 0x80 >> col,
                    b'.' => {}
                    _ => panic!("a row holds only # and ."),
                }
                col += 1;
            }
            assert!(b[at + 8] == b'\n', "a row is 8 characters");
            out[n][row] = bits;
            at += 9;
            row += 1;
        }
        // The blank line after a block; the last block's is the file's end.
        if n + 1 < COUNT {
            assert!(b[at] == b'\n', "a blank line between blocks");
            at += 1;
        }
        n += 1;
    }
    out
}
