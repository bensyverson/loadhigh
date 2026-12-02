//! The note table and the noise channel's polynomial byte
//! (`hUGE_note_table.inc`, `get_note_period`, `get_note_poly`).

/// The period `NRx3`/`NRx4` take for each of the 72 notes, C-3 to B-8
/// (`hUGE_note_table.inc`; tests/it/notes.rs holds this to the vendored file).
pub const NOTE_TABLE: [u16; 72] = [
    44, 156, 262, 363, 457, 547, 631, 710, 786, 854, 923, 986, 1046, 1102, 1155, 1205, 1253, 1297,
    1339, 1379, 1417, 1452, 1486, 1517, 1546, 1575, 1602, 1627, 1650, 1673, 1694, 1714, 1732, 1750,
    1767, 1783, 1798, 1812, 1825, 1837, 1849, 1860, 1871, 1881, 1890, 1899, 1907, 1915, 1923, 1930,
    1936, 1943, 1949, 1954, 1959, 1964, 1969, 1974, 1978, 1982, 1985, 1988, 1992, 1995, 1998, 2001,
    2004, 2006, 2009, 2011, 2013, 2015,
];

/// A cell's note byte from here up is no note (`LAST_NOTE`).
pub(crate) const LAST_NOTE: u8 = 72;
/// The empty cell's note (`NO_NOTE`).
pub(crate) const NO_NOTE: u8 = 90;

/// Bytes in the table: 72 words.
const TABLE_BYTES: usize = 2 * NOTE_TABLE.len();

/// The period of note index `a`, as `get_note_period` reads it: the word at
/// byte `2a` (mod 256) past the table's start. Past its 144 bytes the ROM
/// reads whatever follows the driver, which depends on the build: `tail`
/// holds those bytes if the host knows them, else there is no answer.
pub(crate) fn period(a: u8, tail: &[u8]) -> Option<u16> {
    let at = usize::from(a.wrapping_mul(2));
    if at < TABLE_BYTES {
        return Some(NOTE_TABLE[at / 2]);
    }
    let past = at - TABLE_BYTES;
    let lo = *tail.get(past)?;
    let hi = *tail.get(past + 1)?;
    Some(u16::from(lo) | (u16::from(hi) << 8))
}

/// `get_note_poly`: the noise channel's polynomial counter byte for note
/// `a` (its note index, or what a portamento left of one).
pub(crate) fn poly(a: u8) -> u8 {
    // Invert the order of the numbers.
    let a = !a.wrapping_add(192);
    if a < 7 {
        return a;
    }
    let l = (a >> 2).wrapping_sub(1);
    let c = (a & 3) + 4;
    c | l.rotate_left(4)
}
