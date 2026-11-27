//! Leaf nWdjSb: `sequencer.settle`, which runs for every sounding track on
//! every tick, divides nothing: the wave's level steps on the ticks that
//! are one and two of its envelope's paces after the strike, found by
//! comparing `since` with `pace` and twice it (577 M-cycles for each of the
//! two divisions it began with, on every tick the wave sounds). The
//! levels it sets are the sequencer's own tests' and the audio-log
//! comparisons' (music_sound_rom.rs), which are untouched.

use crate::built_roms::lowered;

const BAND: &str = r"game SeqSettle { target: dmg, edition: 1 }
use std.sequencer
var clock: sequencer.Clock
var part: sequencer.Part
var voice: sequencer.Track
scene Band {
  voices all
  every frame {
    sequencer.step(&clock)
    sequencer.perform(&voice, clock, sequencer.Key(), sequencer.Inst(), part, .wave)
  }
  loop { yield }
}
start Band
";

/// The code of the section for `declaration`, up to the next section.
fn section(asm: &str, declaration: &str) -> String {
    let at = asm
        .find(&format!(":{declaration}\", ROMX"))
        .unwrap_or_else(|| panic!("no section for {declaration}"));
    let rest = &asm[at..];
    let end = rest[1..].find("\nSECTION").map_or(rest.len(), |e| e + 1);
    rest[..end].to_owned()
}

#[test]
fn settle_calls_no_division() {
    let asm = lowered("seq-settle", BAND).expect("emits").1;
    let settle = section(&asm, "sequencer.settle");
    assert!(
        !settle.contains("call Div"),
        "settle still divides:\n{settle}"
    );
}
