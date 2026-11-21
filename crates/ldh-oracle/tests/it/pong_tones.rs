//! Leaf a640Bz's criterion B9l: 01's Pong (examples/pong/pong.ldh), whose
//! four inline tones the effect player plays through std.sound (04 §7a ▸
//! An inline tone), built by ldh-lower and ldh-gb and run through gbcli
//! under pong-rally's keys, agrees with the interpreter at every tick
//! boundary, its sound image included: the sound step's register writes
//! each tick (`$sound`, read from gbcli's audio log by writer) and
//! std.sound's scalars (`vars.sound.*`). fixtures/programs/pong.ldh, the
//! frozen traces' twin, stays silent (project/gotchas.md ▸ Two Pongs).

use ldh_ir::{Input, TraceRecord};
use ldh_oracle::compare;

use crate::built_roms::built_trace_of;
use crate::support::{Case, case, interpret, repo};

/// 01's Pong, with its tones and its tests.
fn pong01() -> String {
    std::fs::read_to_string(repo().join("examples/pong/pong.ldh")).unwrap()
}

/// How many of `records` carry sound writes.
fn sounding(records: &[TraceRecord]) -> usize {
    records.iter().filter(|r| r.sound.is_some()).count()
}

/// pong-rally's keys for its first `ticks` ticks.
fn rally(ticks: u32) -> Case {
    let mut c = case("pong-rally");
    let keys = c
        .input
        .keys
        .iter()
        .filter(|k| k.tick < ticks)
        .cloned()
        .collect();
    c.input = Input {
        ticks,
        keys,
        pokes: Vec::new(),
    };
    c
}

/// The built ROM's run of 01's Pong against the interpreter's, under
/// case `c`'s keys; the records that sounded on the interpreter.
fn agree(test: &str, c: &Case) -> Option<usize> {
    let source = pong01();
    let (rom, scope, shaped) =
        built_trace_of(test, c, &source).unwrap_or_else(|e| panic!("{}: {e}", c.name))?;
    assert!(
        scope.fields.contains("sound"),
        "the layout compares the sound image"
    );
    assert!(scope.fields.contains("vars.sound.fresh"), "{scope:?}");
    let ours = interpret(&shaped, &source);
    let v = compare(&ours, &rom, &scope, "rom");
    assert!(
        v.agrees() && v.interpreter_records == v.other_records,
        "{}:\n{v}",
        c.name
    );
    assert_eq!(sounding(&ours), sounding(&rom), "both sides sound as often");
    Some(sounding(&ours))
}

/// The rally's first 160 ticks: the serve and the first return, whose
/// slide up is struck at tick 152, tuned and stopped (the whole rally is
/// pre-release; a tick of gbcli requests costs about 3 ms).
#[test]
fn pong01_tones_agree_with_the_built_rom() {
    if let Some(n) = agree("pong01-tones", &rally(160)) {
        assert!(
            n >= 4,
            "a strike, its tunes and its stop: {n} records sounded"
        );
    }
}

/// pong-score: a point's octave slide struck by the tick that leaves
/// Play for Result, so it sounds through the cut (the VBlank's step 1
/// goes to step 5a) and the LCD-off tick (main code stands in for the
/// sound step), and the two scene changes after.
#[test]
#[ignore = "pre-release: 600 ticks of gbcli requests, about 1.6 s alone; the rally's first 160 stay warm"]
fn prerelease_pong01_score_agrees_with_the_built_rom_on_its_sound() {
    if let Some(n) = agree("pong01-score", &case("pong-score")) {
        assert!(n > 0, "nothing sounded");
    }
}

/// The whole rally, 1,200 ticks: the CPU's paddle's tone too, a tone
/// cut short by another, and a point's octave slide.
#[test]
#[ignore = "pre-release: 1,200 ticks of gbcli requests, about 3 s alone; the first 300 stay warm"]
fn prerelease_pong01_rally_agrees_with_the_built_rom_on_its_sound() {
    if let Some(n) = agree("pong01-rally", &rally(1200)) {
        assert!(n > 0, "nothing sounded");
    }
}
