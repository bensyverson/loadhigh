//! Review rv121 F3: a queue record whose end would be exactly
//! `QUEUE_END`. QFits keeps two bytes past every record for the WrapRec
//! the next record may need (queue.asm ▸ QFits); without them the record
//! fits, and the next text's WrapRec lands at `QUEUE_END`, the first two
//! bytes of `wTextBuf`, over the two glyphs that text has just copied
//! there.
//!
//! The scene's first tick (LCD off, so it lands unbudgeted) queues, from
//! the queue's start: a group header (4 bytes) with the first of seven
//! 128-glyph entries (8 + 128 bytes each), 956 bytes; then a 60-glyph
//! entry (68 bytes) whose end would be byte 1024, `QUEUE_END`; then a
//! short text at (1, 1).

use crate::text_cells::cell_differences;

/// A `len`-glyph run of the alphabet, starting at `from`.
fn letters(from: usize, len: usize) -> String {
    (0..len)
        .map(|i| char::from(b'A' + ((from + i) % 26) as u8))
        .collect()
}

fn source() -> String {
    let mut s = String::from("game QueueEnd { target: dmg, edition: 1 }\nscene Main {\n");
    for k in 0..7 {
        s += &format!("  text \"{}\" at (0, {})\n", letters(k, 128), 4 * k);
    }
    s += &format!("  text \"{}\" at (0, 28)\n", letters(7, 60));
    s += "  text \"QZ0123456789\" at (1, 1)\n  loop { yield }\n}\nstart Main\n";
    s
}

#[test]
fn a_record_ending_at_queue_end_leaves_room_for_the_wrap() {
    let Some(differ) = cell_differences("queue-end", &source(), 3) else {
        return;
    };
    assert!(differ.is_empty(), "{}", differ.join("\n"));
}
