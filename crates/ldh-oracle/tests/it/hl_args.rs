//! Step 4.7 (leaf waj8Ce; ldh-gb hlargs.rs): a callee whose first parameter
//! is a pointer receives it in `HL`. The caller moves that argument's address
//! prologue to just before the `call` and drops its stores into the callee's
//! frame; the callee spills `HL` to the slot at entry and serves its first
//! prologue from `HL`. Here a pointer-first `proc` is called directly from a
//! scene's main, from an actor's handler, from an awaited task, and re-passed
//! through a chain, and each agrees with the interpreter with the switch on.
//! The measuring build spells every call through its `Far<r>` trampoline,
//! which forwards `HL` untouched.

use crate::built_roms::lowered_with;
use crate::rv114_probes::{must_agree, ticks};
use ldh_gb::TrackSwitches as Switches;

const ON: Switches = Switches::DEFAULT;
const OFF: Switches = Switches {
    hl_args: false,
    ..Switches::DEFAULT
};

/// `touch` and `inner` each take a pointer first and loop, so both stay
/// routines (the inline pass expands only a call-free body of at most 16
/// ops). `touch` re-passes its pointer to `inner`; a scene's main, an actor's
/// handler and an awaited task each call `touch`.
const SRC: &str = r"game HlArgs { target: dmg, edition: 1 }
record Rec { a: u8 = 1, b: u8 = 2, c: u8 = 3, d: u8 = 4, e: u8 = 5, f: u8 = 6, g: u8 = 7, h: u8 = 8 }
var r1: Rec
var r2: Rec
var acc: u8 = 0
var n: u8 = 0
proc inner(inout r: Rec, k: u8) {
  for j in 0..3 {
    r.a = r.a +% k
    r.b = r.b +% r.a
    r.c = r.c +% r.b
    r.d = r.d +% r.c
    r.e = r.e +% r.d
    r.f = r.f +% r.e
    r.g = r.g +% r.f
    r.h = r.h +% r.g
  }
  r.a = r.a +% r.h
  r.b = r.b +% r.a
}
proc touch(inout r: Rec, k: u8) {
  inner(&r, k)
  for j in 0..2 {
    r.a = r.a +% r.f
    r.b = r.b +% r.a
    r.c = r.c +% r.b
    r.d = r.d +% r.c
    r.e = r.e +% r.d
    r.f = r.f +% r.e
    r.g = r.g +% r.f
    r.h = r.h +% r.g
  }
  acc = acc +% r.h
  r.a = r.a +% acc
}
task work(k: u8) {
  touch(&r1, k)
  yield
}
actor A 8x8 {
  every frame { touch(&r2, 2) }
}
scene S {
  spawn A()
  loop {
    touch(&r1, 1)
    await work(3)
    n += 1
    yield
  }
}
start S
";

/// The scripts' and routines' code of `source`'s assembly under `sw`, with no
/// optimization pass, so `inner` and `touch` stay routines (the inline pass
/// would expand a small one) and the re-pass chain keeps its call.
fn code_of(source: &str, sw: Switches) -> String {
    let asm = ldh_gb::track_with(sw, || {
        lowered_with("hlargs", source, &ldh_opt::Passes::none())
            .expect("emits")
            .1
    });
    let at = asm.find("\nS0_B0:").expect("the first script");
    asm[at..].to_owned()
}

/// With the switch on, a first-pointer argument's prologue sits right before
/// its call (the frame stores gone) and the callee spills `HL` at entry; with
/// it off, the prologue is followed by the stores, not the call.
#[test]
fn the_first_pointer_argument_goes_in_hl() {
    let on = code_of(SRC, ON);
    let off = code_of(SRC, OFF);
    // The moved prologue ends `ld l, a` directly before the call.
    assert!(on.contains("\tld l, a\n\tcall "), "{on}");
    assert!(!off.contains("\tld l, a\n\tcall "), "{off}");
    // The callee spills HL to its slot at entry: a routine entry label
    // followed by `ld a, l` and a store.
    assert!(on.contains("_B0:\n\tld a, l\n\tld ["), "{on}");
    assert!(on.len() < off.len(), "on {} off {}", on.len(), off.len());
}

/// The measuring build calls every routine through its `Far<r>` trampoline;
/// the convention still moves the prologue before the (trampoline) call.
#[test]
fn a_banked_call_through_its_trampoline_keeps_the_argument_in_hl() {
    let parses = vec![ldh_syntax::check("hlargs", SRC)];
    let checked = ldh_check::check(&parses);
    let lir = ldh_lower::lower(&checked).expect("lowers");
    let banked = ldh_gb::track_with(ON, || ldh_gb::emit_measuring(&lir)).expect("measuring");
    assert!(
        banked.asm.contains("\tld l, a\n\tcall Far"),
        "no moved prologue before a Far call"
    );
    let off = ldh_gb::track_with(OFF, || ldh_gb::emit_measuring(&lir)).expect("measuring");
    assert!(
        !off.asm.contains("\tld l, a\n\tcall Far"),
        "off side moved a prologue"
    );
}

/// The module's smoke: every caller kind (a scene's main, an actor's handler,
/// an awaited task, and the re-pass chain) agrees with the interpreter with
/// the switch on.
#[test]
fn every_caller_kind_agrees_with_the_interpreter() {
    ldh_gb::track_with(ON, || must_agree("hlargs", SRC, &ticks(30)));
}

/// The switch off, the same program agrees (its off side).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_the_first_pointer_off_agrees_with_the_interpreter() {
    ldh_gb::track_with(OFF, || must_agree("hlargs-off", SRC, &ticks(30)));
}
