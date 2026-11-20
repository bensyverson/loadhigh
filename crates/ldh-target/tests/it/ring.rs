//! The write queue's ring as bytes (04 §7 ▸ A full queue stalls the tick;
//! leaf f9OhQn): each record's size as ldh-gb's queue.asm lays it out, and
//! where QFits puts the next one, so the interpreter blocks an append
//! exactly where the ROM does.

use ldh_target::{Fit, QueueRing, Record, Target};

fn ring() -> QueueRing {
    Target::Dmg.profile().write_budget.ring
}

#[test]
fn the_dmg_ring_is_s3s_1024_bytes_with_queue_asms_layouts() {
    let r = ring();
    assert_eq!(r.bytes, 1024);
    assert_eq!(r.size(Record::Header), 4);
    assert_eq!(r.size(Record::Column), 6);
    assert_eq!(r.wrap, 2);
}

#[test]
fn an_entry_is_eight_bytes_and_its_data_padded_to_even() {
    let r = ring();
    assert_eq!(r.size(Record::Entry(1)), 10);
    assert_eq!(r.size(Record::Entry(2)), 10);
    assert_eq!(r.size(Record::Entry(3)), 12);
    assert_eq!(r.size(Record::Entry(128)), 136);
}

#[test]
fn an_empty_ring_takes_a_record_at_the_tail() {
    assert_eq!(ring().fit(0, 0, 140), Some(Fit { at: 0, wrap: None }));
    assert_eq!(
        ring().fit(300, 300, 140),
        Some(Fit {
            at: 300,
            wrap: None
        })
    );
}

#[test]
fn past_the_head_a_record_keeps_two_bytes_before_the_end_for_a_wrap() {
    // 1,024 - 2 - 140 = 882: the last tail a 140-byte record fits at.
    assert_eq!(
        ring().fit(10, 882, 140),
        Some(Fit {
            at: 882,
            wrap: None
        })
    );
}

#[test]
fn a_record_that_would_not_end_two_bytes_short_wraps_to_the_start() {
    assert_eq!(
        ring().fit(200, 883, 140),
        Some(Fit {
            at: 0,
            wrap: Some(883)
        })
    );
}

#[test]
fn a_wrap_is_written_only_when_the_record_then_fits_below_the_head() {
    // At the start the record would end at the head: no wrap, no fit.
    assert_eq!(ring().fit(140, 883, 140), None);
    assert_eq!(
        ring().fit(141, 883, 140),
        Some(Fit {
            at: 0,
            wrap: Some(883)
        })
    );
    // The queue restarted at 0 and filled to its end: nothing below.
    assert_eq!(ring().fit(0, 1000, 140), None);
}

#[test]
fn below_the_head_a_record_must_end_short_of_it() {
    assert_eq!(
        ring().fit(500, 100, 399),
        Some(Fit {
            at: 100,
            wrap: None
        })
    );
    assert_eq!(ring().fit(500, 100, 400), None);
}

#[test]
fn a_group_holds_when_it_and_its_largest_reservation_and_a_wrap_fit() {
    // A 20-wide map's 32 rows: 4 + 32 × 28 = 900 bytes, the header and
    // first row reserved together as 32; the whole hardware map, 4 + 32 ×
    // 40 = 1,284 bytes (`clear(bg)`), does not fit.
    assert!(ring().holds(900, 32));
    assert!(!ring().holds(1284, 44));
    assert!(ring().holds(1024 - 44 - 2, 44));
    assert!(!ring().holds(1024 - 44 - 1, 44));
}

/// Question 812 (b): a fill entry is one byte repeated, kept in the ring
/// as the entry's 8 bytes with the byte where an entry has its pad length
/// (queue.asm ▸ QAppendFill), however long its run, up to the copier's
/// longest unrolled run, a hardware map's row.
#[test]
fn a_fill_is_eight_bytes_however_long_its_run() {
    let r = ring();
    assert_eq!(r.size(Record::Fill), 8);
    assert_eq!(r.fill_max, 32);
}

/// The whole hardware map as 32 fills, 4 + 32 × 8 = 260 bytes, fits the
/// ring with room to spare where its 32 copies (1,284 bytes) do not.
#[test]
fn clear_bgs_whole_map_of_fills_fits_the_ring() {
    let r = ring();
    let group = u32::from(r.size(Record::Header)) + 32 * u32::from(r.size(Record::Fill));
    assert_eq!(group, 260);
    assert!(r.holds(group, r.size(Record::Header) + r.size(Record::Fill)));
}
