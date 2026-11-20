//! Leaf oyvY8P (review rv77b F3): keeping the last whole tick's state, so a
//! stop part way through a tick shows that tick's (07 Revision 34), costs
//! a run little. a6666bec kept it by building a whole `TraceRecord` after
//! every tick, which made `ldh run` on Pong 5.9 times slower in a release
//! build (5.1 times a bare `drive` in a debug build). `play` now costs no
//! more than three times a bare `drive` of the same ticks, which keeps no
//! state at all: 1.7 times in a debug build on 2026-11-14, so the bound
//! leaves room for a loaded machine and still catches a record per tick.

use std::fs;
use std::time::{Duration, Instant};

use ldh_interp::{Control, Interp, RunOptions, drive, play};

use crate::support::{check, fixtures, input, parse_clean};

const TICKS: u32 = 20_000;
const ROUNDS: usize = 5;

fn go(_: &Interp<'_>) -> Control {
    Control::Go
}

#[test]
#[ignore = "pre-release: measures time"]
fn prerelease_timing_play_costs_at_most_three_times_a_bare_drive() {
    let source = fs::read_to_string(fixtures().join("programs/pong.ldh")).unwrap();
    let files = parse_clean("pong.ldh", &source);
    let checked = check(&files);
    let input = input(TICKS, &[]);
    let options = RunOptions::default();
    // Interleaved, the fastest of each: a run sharing cores with other
    // work is only ever slowed.
    let mut bare = Duration::MAX;
    let mut played = Duration::MAX;
    for _ in 0..ROUNDS {
        let t = Instant::now();
        let mut interp = Interp::start(&checked, &options).unwrap();
        drive(&mut interp, &input, &mut go).unwrap();
        bare = bare.min(t.elapsed());

        let t = Instant::now();
        let session = play(&checked, &options, &input, &mut go).unwrap();
        session.end.as_ref().unwrap();
        played = played.min(t.elapsed());
        assert_eq!(session.record().unwrap().tick, TICKS);
    }
    assert!(
        played <= bare * 3,
        "play took {played:?} for {TICKS} ticks, a bare drive {bare:?}"
    );
}
