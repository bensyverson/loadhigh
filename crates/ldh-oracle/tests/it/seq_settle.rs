//! Leaf nWdjSb: `sequencer.settle`, which runs for every sounding track on
//! every tick, divides nothing: the wave's level steps on the ticks that
//! are one and two of its envelope's paces after the strike, found by
//! comparing `since` with `pace` and twice it (577 M-cycles for each of the
//! two divisions it began with, on every tick the wave sounds). The
//! levels it sets are the sequencer's own tests' and the audio-log
//! comparisons' (music_sound_rom.rs), which are untouched.

use ldh_ir::Input;

use crate::built_roms::lowered;
use crate::rv114_probes::{must_agree, ticks};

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

/// Leaf QGYf0R: a wave part on timbre 1 sounds its creature's own shape. A
/// one-step bar strikes again at every step; the creature's `shape` is 0
/// for the first strikes, then 2 from tick 40, so the wave RAM is loaded
/// twice: the organ, then the bell (the ROM's wave RAM is the interpreter's
/// writes to 0xFF30 to 0xFF3F, which `must_agree` holds the ROM to).
const HATS: &str = r"game SeqHats { target: dmg, edition: 1 }
use std.sequencer
var clock: sequencer.Clock
var part: sequencer.Part
var inst: sequencer.Inst
var voice: sequencer.Track
var n: u8 = 0
scene Band {
  voices all
  every frame {
    if n == 0 {
      part.steps[0] = sequencer.Step(note: 3, len: 1)
      part.timbre = 1
      clock.size = 1
      sequencer.resume(&clock)
    }
    if n == 40 { inst.shape = 2 }
    n +|= 1
    sequencer.step(&clock)
    sequencer.perform(&voice, clock, sequencer.Key(), inst, part, .wave)
  }
  loop { yield }
}
start Band
";

/// The packed wave RAM bytes of a 32-sample shape declared in std.sequencer.
fn packed(name: &str) -> Vec<u8> {
    let src = include_str!("../../../ldh-std/std/sequencer.ldh");
    let at = src
        .find(&format!("let {name}: u8[32] = ["))
        .expect("the table");
    let body = &src[at..];
    let body = &body[body.find("= [").unwrap() + 3..];
    let body = &body[..body.find("\n]").unwrap()];
    let samples: Vec<u8> = body
        .lines()
        .map(|l| l.split("//").next().unwrap())
        .flat_map(|l| {
            l.split(',')
                .filter_map(|v| v.trim().parse().ok())
                .collect::<Vec<u8>>()
        })
        .collect();
    assert_eq!(samples.len(), 32, "{name}");
    samples.chunks(2).map(|p| (p[0] << 4) | p[1]).collect()
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_wave_part_on_timbre_one_loads_its_creatures_shape_on_the_rom() {
    let parse = ldh_syntax::check("hats.ldh", HATS);
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    let files = [parse];
    let checked = ldh_check::check(&files);
    let input = Input {
        ticks: 90,
        keys: Vec::new(),
        pokes: Vec::new(),
    };
    let writes: Vec<(u16, u8)> = ldh_interp::trace(&checked, &input)
        .expect("the interpreter runs it")
        .iter()
        .filter_map(|r| r.sound.clone())
        .flatten()
        .filter(|w| (0xFF30..0xFF40).contains(&w.0))
        .collect();
    // Two loads (the shape is loaded only when it changes), 16 bytes each.
    assert_eq!(writes.len(), 32, "{writes:x?}");
    let bytes: Vec<u8> = writes.iter().map(|w| w.1).collect();
    assert_eq!(bytes[..16], packed("ORGAN"), "the first load");
    assert_eq!(bytes[16..], packed("BELL"), "the second load");
    must_agree("seq-hats", HATS, &ticks(90));
}
