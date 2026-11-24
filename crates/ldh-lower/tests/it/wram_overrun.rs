//! A program whose placements overrun WRAM is refused with the figures
//! that say why (leaf tGcOM4): the region that did not fit and its bytes,
//! what is left where it would go, each half's use, and the largest
//! symbols placed before it, so the agent need not shrink a map to find
//! the cause. The refusal is a `LowerError::Overrun`, which `ldh build`
//! prints and `ldh budget --wram` renders as its report.

use ldh_lower::LowerError;

use crate::support::lower_text;

/// A game that draws text (so it has a write queue) after `vars` of
/// state: arrays of bytes sized to leave no room for the queue.
fn game(vars: &str) -> String {
    format!(
        "game G {{ target: dmg, edition: 1 }}
{vars}scene S {{
  text \"HI\" at (0, 0)
  loop {{ yield }}
}}
start S
"
    )
}

fn overrun(text: &str) -> ldh_lower::WramOverrun {
    match lower_text("p", text) {
        Err(LowerError::Overrun(o)) => *o,
        other => panic!("not an overrun: {other:?}"),
    }
}

/// Two arrays, one a half, leave the second half too little for the 1,152-byte queue.
const FULL: &str = "var a: u8[3000]\nvar b: u8[3000]\n";

#[test]
fn the_write_queue_that_does_not_fit_is_named_with_its_bytes() {
    let o = overrun(&game(FULL));
    assert_eq!(o.region, "write queue");
    assert_eq!(o.need, 1024 + 128, "the ring and the text buffer");
    assert!(o.available < o.need, "{o:?}");
    assert_eq!(o.capacity, 8192 - 256, "WRAM less the stack");
}

#[test]
fn each_half_of_wram_reports_what_it_holds_and_what_is_left() {
    let o = overrun(&game(FULL));
    let names: Vec<&str> = o.halves.iter().map(|h| h.name).collect();
    assert_eq!(names, ["WRAM0", "WRAMX"]);
    assert_eq!(o.halves[0].from, 0xC000);
    assert_eq!(o.halves[1].from, 0xD000);
    // Each array fills most of a half (the first array's half has bytes
    // over, too few for the queue in one piece after the second); the
    // second half's capacity leaves the stack out.
    assert_eq!(o.halves[0].size, 4096);
    assert_eq!(o.halves[1].size, 4096 - 256);
    for h in &o.halves {
        assert!((3000..h.size).contains(&h.used), "{h:?}");
    }
    let used: u32 = o.halves.iter().map(|h| h.used).sum();
    assert!(
        used <= o.end - 0xC000,
        "the bytes laid out before the region"
    );
}

#[test]
fn the_largest_symbols_placed_before_it_are_listed_biggest_first() {
    let o = overrun(&game(FULL));
    assert_eq!(o.largest[0], ("wVar_a".to_owned(), 3000), "{:?}", o.largest);
    assert_eq!(o.largest[1], ("wVar_b".to_owned(), 3000), "{:?}", o.largest);
}

#[test]
fn the_message_states_every_figure_in_its_own_words() {
    let msg = LowerError::Overrun(Box::new(overrun(&game(FULL)))).to_string();
    for part in [
        "overrun WRAM",
        "write queue",
        "1,152",
        "7,936",
        "WRAM0",
        "WRAMX",
        "wVar_a 3,000",
    ] {
        assert!(msg.contains(part), "{part} not in: {msg}");
    }
}

#[test]
fn a_program_that_fits_is_not_refused() {
    lower_text("p", &game("var a: u8[300]\n")).expect("lowers");
}
