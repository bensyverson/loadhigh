//! A full queue stalls the tick (04 §7; leaf f9OhQn): the visible lane is
//! the ROM's ring of whole records (ldh-target's `QueueRing`, 1,024
//! bytes), and an append that finds no room runs one budgeted drain of
//! the published groups and tries again, so a backlog that grows tick
//! after tick stops growing where the ring is full instead of without
//! bound. A tick whose own group passes the ring, with nothing published
//! left to drain, could wait for ever: a debug error, the ROM's QFull.

use ldh_interp::{DebugCheck, RunError, TraceShape};
use ldh_ir::TraceRecord;

use crate::support::{input, parse_clean, run_shaped};

fn shaped(src: &str, ticks: u32) -> Result<Vec<TraceRecord>, RunError> {
    let files = parse_clean("t.ldh", src);
    let shape = TraceShape {
        display: true,
        ..TraceShape::default()
    };
    run_shaped(&files, &input(ticks, &[]), shape)
}

fn texts(n: usize, indent: &str) -> String {
    let long = "x".repeat(128);
    (0..n)
        .map(|r| format!("{indent}text \"{long}\" at (0, {})\n", 4 * (r % 8)))
        .collect()
}

/// Each tick from tick 1 queues two 128-glyph texts, 2 × 133 + H = 274
/// charged and 4 + 2 × 136 = 276 bytes, against B = 170: unbounded, the
/// backlog would grow by 104 a tick.
fn steady() -> String {
    format!(
        "game G {{ target: dmg, edition: 1 }}\nscene Main allow tear {{\n  wait 1\n  loop {{\n{}    wait 1\n  }}\n}}\nstart Main\n",
        texts(2, "    ")
    )
}

#[test]
fn a_steady_backlog_stops_growing_where_the_ring_is_full() {
    let backlog: Vec<u32> = shaped(&steady(), 40)
        .unwrap()
        .iter()
        .map(|r| r.display.unwrap().backlog.visible)
        .collect();
    // Unbounded it would reach 104 × 38 by the end; the ring holds at
    // most its 1,024 bytes of records, each at least its charge here less
    // 4 a group (136 for 133, 4 for H = 8).
    let most = *backlog.iter().max().unwrap();
    assert!(most < 1024, "{backlog:?}");
    assert!(backlog[39] > 0, "{backlog:?}");
    // It settles into a cycle: the last ticks' backlog repeats.
    let tail = &backlog[20..];
    let period = (1..13).find(|&p| tail.iter().zip(&tail[p..]).all(|(a, b)| a == b));
    assert!(period.is_some(), "{backlog:?}");
}

#[test]
fn a_blocked_drain_tears_as_a_ticks_drain_does() {
    let tears: Vec<u32> = shaped(&steady(), 40)
        .unwrap()
        .iter()
        .map(|r| r.display.unwrap().tear)
        .collect();
    // A tick's own drain tears at most once; past where the ring fills,
    // a tick also runs the drains its blocked appends ask for, each
    // stopping inside a group, so some tick counts two.
    assert!(tears.windows(2).any(|w| w[1] - w[0] >= 2), "{tears:?}");
}

#[test]
fn one_ticks_group_past_the_ring_with_the_lcd_on_is_a_debug_error() {
    // 4 + 12 × 136 = 1,636 bytes in tick 1, with nothing published, past
    // the 1,024-byte ring.
    let src = format!(
        "game G {{ target: dmg, edition: 1 }}\nscene Main allow tear {{\n  wait 1\n{}  loop {{ yield }}\n}}\nstart Main\n",
        texts(12, "  ")
    );
    match shaped(&src, 4) {
        Err(RunError::Debug {
            tick: 1,
            check: DebugCheck::QueueFull { .. },
        }) => {}
        other => panic!("expected the full queue's debug check at tick 1, got {other:?}"),
    }
}

#[test]
fn the_same_group_in_a_scenes_first_tick_lands_with_the_display_off() {
    let src = format!(
        "game G {{ target: dmg, edition: 1 }}\nscene Main allow tear {{\n{}  loop {{ yield }}\n}}\nstart Main\n",
        texts(12, "  ")
    );
    let r = shaped(&src, 3).unwrap();
    assert!(r.iter().all(|r| r.display.unwrap().backlog.visible == 0));
}

/// Question 813 (b): the record's `display.blocked` counts the drains the
/// run's blocked appends have asked for, as the ROM counts the requests
/// its VBlank serves: none before the ring fills, then more as ticks block.
#[test]
fn the_record_counts_the_drains_blocked_appends_ask_for() {
    let blocked: Vec<u32> = shaped(&steady(), 40)
        .unwrap()
        .iter()
        .map(|r| r.display.unwrap().blocked)
        .collect();
    assert_eq!(blocked[..3], [0, 0, 0], "{blocked:?}");
    assert!(blocked[39] > 0, "{blocked:?}");
    assert!(blocked.windows(2).all(|w| w[0] <= w[1]), "{blocked:?}");
}

/// A run that never blocks writes no `blocked`, so the traces frozen
/// before the field existed read and write as they did.
#[test]
fn a_run_that_never_blocks_traces_no_blocked_field() {
    let src = "game G { target: dmg, edition: 1 }\nscene Main {\n  wait 1\n  text \"HI\" at (0, 0)\n  loop { yield }\n}\nstart Main\n";
    let records = shaped(src, 3).unwrap();
    let line = records[2].to_json_line();
    assert!(line.contains("\"display\""), "{line}");
    assert!(!line.contains("blocked"), "{line}");
}

/// The ROM keeps `hTear` and `hBlocked` in 16 bits (ldh-gb queue.asm), so
/// the record's `display.tear` and `display.blocked` wrap past 65,535 as
/// they do there (review rv170, leaf Swijfa): a long run's counts never
/// pass 16 bits, and each steps back to near 0 once.
#[test]
#[ignore = "pre-release: tens of thousands of ticks of a full queue"]
fn prerelease_the_tear_and_blocked_counts_wrap_at_16_bits() {
    let records = shaped(&steady(), TICKS_PAST_A_WRAP).unwrap();
    let tear: fn(ldh_ir::Display) -> u32 = |d| d.tear;
    let blocked: fn(ldh_ir::Display) -> u32 = |d| d.blocked;
    for (name, pick) in [("tear", tear), ("blocked", blocked)] {
        let counts: Vec<u32> = records.iter().map(|r| pick(r.display.unwrap())).collect();
        assert!(counts.iter().all(|&n| n <= 0xFFFF), "{name} past 16 bits");
        let wraps = counts.windows(2).filter(|w| w[1] < w[0]).count();
        assert_eq!(wraps, 1, "{name}: last {}", counts[counts.len() - 1]);
    }
}

/// Enough ticks of `steady` for both counts to pass 65,535 once.
const TICKS_PAST_A_WRAP: u32 = 70_000;

/// Leaf zirPjv: the debug error says what to do: a tick's writes land
/// only in a scene's first tick or a `cut`'s body, so a first scene whose
/// drawing outgrows the ring needs a cut first.
#[test]
fn the_full_queue_message_says_a_first_scene_needs_a_cut() {
    let check = DebugCheck::QueueFull { bytes: 136 };
    let message = check.to_string();
    assert!(message.contains("no room in the write queue"), "{message}");
    assert!(
        message.contains("a first scene needs a `cut` first"),
        "{message}"
    );
}
