//! Review rv95hl of step 4.7 (3a5dd90a, ldh-gb hlargs.rs): the first pointer
//! argument in HL. Probes the brief asked for that the author's tests did not
//! run: a placed banked build where a pointer-first routine is called near from
//! one scene's bank and through its `Far` trampoline from another, compared with
//! the interpreter; a callee whose first prologue is not servable (HL taken
//! before it) still agreeing through the entry spill; and a re-pass of a field
//! address (offset-k prologue) where the callee-side serve and the caller-side
//! move edit the same prologue.

use std::collections::BTreeMap;

use ldh_gb::{BankPlan, Place, TrackSwitches as Switches, Unit};

use crate::banks_rom::{agrees, lowered};
use crate::built_roms::{build, lowered_with};
use crate::rv114_probes::{must_agree, ticks};
use crate::support::{gbcli, workdir};

const ON: Switches = Switches::DEFAULT;
const OFF: Switches = Switches {
    hl_args: false,
    ..Switches::DEFAULT
};

/// A pointer-first `proc` with a loop, so it stays a routine with no passes.
const TWO_BANKS: &str = r"game HlTwoBanks { target: dmg, edition: 1 }
record Rec { a: u8 = 1, b: u8 = 2, c: u8 = 3, d: u8 = 4 }
var r1: Rec
var r2: Rec
var i: u8 = 0
var beats: u8 = 0
proc touch(inout r: Rec, k: u8) {
  for j in 0..3 {
    r.a = r.a +% k
    r.b = r.b +% r.a
    r.c = r.c +% r.b
    r.d = r.d +% r.c
  }
  r.a = r.a +% r.d
}
actor T 8x8 {
  every frame { beats += 1 }
}
scene One {
  spawn T()
  loop {
    touch(&r1, 1)
    i += 1
    if i == 6 { goto Two }
    yield
  }
}
scene Two {
  spawn T()
  loop {
    touch(&r2, 2)
    i += 1
    if i == 13 {
      i = 0
      goto One
    }
    yield
  }
}
start One
";

/// `touch` in scene One's bank (2): One calls its entry near, Two (bank 5)
/// calls it through `Far0`. Both call sites are rewritten and the ROM agrees.
#[test]
fn a_pointer_first_routine_called_from_two_banks_agrees_with_the_interpreter() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let p = lowered("rv95hl-2bank", TWO_BANKS, false);
    let touch = p
        .routines
        .iter()
        .position(|r| r.name == "touch")
        .expect("touch stays a routine with no passes");
    assert!(p.routines[touch].first_ptr.is_some(), "the frame fact");
    let mut places = BTreeMap::new();
    for (s, script) in p.scripts.iter().enumerate() {
        let place = match script.owner {
            ldh_ir::lir::ScriptOwner::Scene(0) => Place::Bank(2),
            ldh_ir::lir::ScriptOwner::Scene(_) => Place::Bank(5),
            ldh_ir::lir::ScriptOwner::Kind(_) => Place::Rom0,
        };
        places.insert(Unit::Script(s), place);
    }
    places.insert(Unit::Routine(touch), Place::Bank(2));
    let plan = BankPlan {
        scene_banks: vec![2, 5],
        places,
        used: Vec::new(),
    };
    let asm = ldh_gb::track_with(ON, || ldh_gb::emit_banked(&p, &plan)).expect("banked assembly");
    // A top-level `var` argument is the Abs form: `ld hl, addr` before the
    // call. Both the near call (One, bank 2) and the Far call (Two, bank 5)
    // carry it, and the callee spills HL at entry.
    assert!(
        asm.contains("ld hl, $C016\n\tcall Far0"),
        "no Abs argument before the Far call:\n{asm}"
    );
    assert!(
        asm.contains("ld hl, $C012\n\tcall S3_B0"),
        "no Abs argument before the near call:\n{asm}"
    );
    assert!(
        asm.contains("S3_B0:\n\tld a, l\n\tld ["),
        "no entry spill:\n{asm}"
    );
    let work = workdir("rv95hl", "2bank");
    let Some(rom) = build(&bin, &work, "2bank", &asm) else {
        return;
    };
    agrees(&bin, &work, "2bank", TWO_BANKS, &p, &rom, 40);
}

/// The whole flat assembly of `source` under `sw`, no optimization passes.
fn asm_of(name: &str, source: &str, sw: Switches) -> String {
    ldh_gb::track_with(sw, || {
        lowered_with(name, source, &ldh_opt::Passes::none())
            .expect("emits")
            .1
    })
}

/// A callee whose first statement takes HL before it reads its pointer: the
/// first prologue is not servable, so the entry spill alone must carry the
/// pointer. The ROM still agrees, and the spill is present while the first
/// prologue keeps its load.
const NOT_SERVABLE: &str = r"game HlNotServable { target: dmg, edition: 1 }
record Rec { a: u8 = 1, b: u8 = 2, c: u8 = 3, d: u8 = 4 }
var r1: Rec
var acc: u8 = 0
proc touch(inout r: Rec, k: u8) {
  acc = acc +% k
  acc = acc +% k
  for j in 0..3 {
    r.a = r.a +% acc
    r.b = r.b +% r.a
    r.c = r.c +% r.b
    r.d = r.d +% r.c
  }
  r.a = r.a +% r.d
}
scene S {
  loop {
    touch(&r1, 1)
    yield
  }
}
start S
";

#[test]
fn a_callee_whose_first_prologue_is_not_servable_still_agrees() {
    let on = asm_of("rv95hl-ns", NOT_SERVABLE, ON);
    // The entry spill is there (a routine entry label, then ld a, l / ld [).
    assert!(
        on.contains("_B0:\n\tld a, l\n\tld ["),
        "no entry spill:\n{on}"
    );
    ldh_gb::track_with(ON, || must_agree("rv95hl-ns", NOT_SERVABLE, &ticks(20)));
}

/// A re-pass of a field address: `touch`'s first statement passes `&r.sub`
/// (an offset-k pointer prologue) to `inner`. The callee-side serve of that
/// prologue and the caller-side move of it edit the same items.
const FIELD_REPASS: &str = r"game HlFieldRepass { target: dmg, edition: 1 }
record Sub { x: u8 = 1, y: u8 = 2 }
record Rec { a: u8 = 0, sub: Sub, b: u8 = 0 }
var r1: Rec
var acc: u8 = 0
proc inner(inout s: Sub, k: u8) {
  for j in 0..3 {
    s.x = s.x +% k
    s.y = s.y +% s.x
  }
  s.x = s.x +% s.y
}
proc touch(inout r: Rec, k: u8) {
  inner(&r.sub, k)
  for j in 0..2 {
    r.a = r.a +% r.b
  }
  acc = acc +% r.a
}
scene S {
  loop {
    touch(&r1, 1)
    yield
  }
}
start S
";

#[test]
fn a_field_address_repass_agrees_with_the_interpreter() {
    ldh_gb::track_with(ON, || must_agree("rv95hl-field", FIELD_REPASS, &ticks(20)));
}

/// The same re-pass, inspecting the emitted text for a stray `ld a, l` left
/// where the served prologue's load was dropped but its offset step was moved.
///
/// rv95hl finding (minor): `touch`'s first statement passes `&r.sub`, an
/// offset-k prologue. The callee-side serve (`try_serve`) drops the load and
/// inserts `ld a, l` before the `add k`; the caller-side move drops the whole
/// prologue *including that `add k`* and re-inserts the prologue before the
/// call. The serve's inserted `ld a, l` survives as a dead instruction (the
/// next line reloads A), and the convention grows the code here. In the ON
/// text `touch`'s entry reads: spill (`ld a, l` / `ld [slot], a` / …), then a
/// stray `ld a, l` immediately followed by `ld a, [k]`. The spill's own
/// `ld a, l` is followed by `ld [`, so `ld a, l` followed by `ld a, ` marks
/// the stray. Not wrong code (the agreement probe passes); a missed saving.
#[test]
#[ignore = "red probe: eyL7fK, the dead `ld a, l` the serve and caller move leave"]
fn a_field_address_repass_leaves_no_stray_load() {
    let on = asm_of("rv95hl-field", FIELD_REPASS, ON);
    let off = asm_of("rv95hl-field", FIELD_REPASS, OFF);
    assert!(
        !on.contains("\tld a, l\n\tld a, "),
        "a stray dead `ld a, l` survived the serve+move overlap:\n{}",
        section_of(&on, ":touch")
    );
    assert!(on.len() <= off.len(), "on {} off {}", on.len(), off.len());
}

/// The section whose header holds `tag`, for a focused failure message.
fn section_of(asm: &str, tag: &str) -> String {
    let start = asm
        .lines()
        .position(|l| l.starts_with("SECTION") && l.contains(tag))
        .unwrap_or(0);
    let lines: Vec<&str> = asm.lines().collect();
    let end = lines[start + 1..]
        .iter()
        .position(|l| l.starts_with("SECTION"))
        .map(|p| start + 1 + p)
        .unwrap_or(lines.len());
    lines[start..end].join("\n")
}
