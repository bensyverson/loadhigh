//! Review rv114's probes of ldh-lower's fixes for rv112 (commit cad9713b):
//! small programs lowered, emitted, built through gbcli and compared with
//! the interpreter, as rv113_probes.rs does. Each probe asserts what the
//! language requires, so a red probe is a finding.

use ldh_ir::{Input, TraceRecord};
use ldh_oracle::compare;
use ldh_oracle::gbcli::{Plan, Serve, Symbols, run_rom};

use crate::built_roms::build;
use crate::support::{Case, gbcli, interpret, workdir};

/// What became of a probe program.
// The refusal texts are read only through Debug, in a failing probe's message.
#[derive(Debug)]
#[allow(dead_code)]
enum Outcome {
    /// No gbcli or RGBDS here.
    Skipped,
    /// ldh-lower refused it.
    Unlowered(String),
    /// ldh-gb refused it.
    Unemitted(String),
    /// Built and compared: the verdict's text, empty when it agrees.
    Compared(String),
}

/// A probe program built and run on the ROM: its records, the case the
/// interpreter runs, and the plan whose scope the two are compared over.
struct OnRom {
    records: Vec<TraceRecord>,
    case: Case,
    plan: Plan,
}

fn run(name: &str, source: &str, input: &str) -> Outcome {
    let r = match on_rom(name, source, input) {
        Ok(r) => r,
        Err(o) => return o,
    };
    let v = compare(
        &interpret(&r.case, source),
        &r.records,
        &r.plan.scope(),
        "rom",
    );
    assert!(v.fields > 0, "{name}: nothing compared");
    Outcome::Compared(if v.agrees() {
        String::new()
    } else {
        v.to_string()
    })
}

/// The ROM's records of a probe program the lowering and the emitter
/// accept, compared with nothing: for the ticks past an interpreter's
/// debug-check stop, where the ROM, which makes no debug checks, runs on.
/// None without gbcli or RGBDS.
pub fn rom_records(name: &str, source: &str, input: &str) -> Option<Vec<TraceRecord>> {
    match on_rom(name, source, input) {
        Ok(r) => Some(r.records),
        Err(Outcome::Skipped) => None,
        Err(o) => panic!("{name}: {o:?}"),
    }
}

fn on_rom(name: &str, source: &str, input: &str) -> Result<OnRom, Outcome> {
    let Some(bin) = gbcli() else {
        return Err(Outcome::Skipped);
    };
    let file = format!("{name}.ldh");
    let parses = vec![ldh_syntax::check(&file, source)];
    assert!(
        parses[0].errors().is_empty(),
        "{name}: {:?}",
        parses[0].errors()
    );
    let checked = ldh_check::check(&parses);
    let errs: Vec<_> = checked
        .diagnostics
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| format!("{:?} {}", d.code, d.message))
        .collect();
    assert!(errs.is_empty(), "{name}: checker errors {errs:?}");
    let lir = match ldh_lower::lower(&checked) {
        Ok(l) => crate::built_roms::optimized(l),
        Err(e) => return Err(Outcome::Unlowered(e.to_string())),
    };
    let asm = match ldh_gb::emit(&lir) {
        Ok(a) => a,
        Err(e) => return Err(Outcome::Unemitted(e.to_string())),
    };
    let layout = ldh_lower::layout_map(&lir);
    let work = workdir("rv114", name);
    let Some(rom) = build(&bin, &work, name, &asm) else {
        return Err(Outcome::Skipped);
    };
    let sym = std::fs::read_to_string(rom.with_extension("sym")).expect("the ROM's .sym");
    let plan = Plan::new(&layout, &Symbols::parse(&sym)).expect("the lowered layout");
    let input = Input::from_json(input).unwrap();
    let mut serve =
        Serve::start(&bin, &work, Some((&format!("rv114-{name}"), &rom))).expect("gbcli serve");
    let records = match run_rom(&mut serve, &plan, &input) {
        Ok(r) => r,
        Err(e) => return Err(Outcome::Compared(format!("the ROM did not run: {e}"))),
    };
    let case = Case {
        name: name.into(),
        program: name.into(),
        input,
        layout,
    };
    Ok(OnRom {
        records,
        case,
        plan,
    })
}

/// The probe must build and agree; a refusal is reported as such.
pub fn must_agree(name: &str, source: &str, input: &str) {
    match run(name, source, input) {
        Outcome::Skipped => eprintln!("skipped {name}: no gbcli or RGBDS"),
        Outcome::Compared(v) => assert!(v.is_empty(), "{name} diverges:\n{v}"),
        other => panic!("{name}: {other:?}"),
    }
}

/// The probe must build and agree, or be refused by the lowering with a
/// reason holding `why`.
pub fn agrees_or_is_refused(name: &str, source: &str, input: &str, why: &str) {
    match run(name, source, input) {
        Outcome::Skipped => eprintln!("skipped {name}: no gbcli or RGBDS"),
        Outcome::Compared(v) => assert!(v.is_empty(), "{name} diverges:\n{v}"),
        Outcome::Unlowered(e) if e.contains(why) => eprintln!("refused {name}: {e}"),
        other => panic!("{name}: {other:?}"),
    }
}

pub fn ticks(n: u32) -> String {
    format!(r#"{{"ticks": {n}, "keys": [], "pokes": []}}"#)
}

/// Revision 111 (8) widens a compare of two integer types by `Cast` into
/// the type holding both (u8 with i8: i16), but ldh-gb has no widening
/// `Cast` row, so every such compare is refused at emit ("no pattern-table
/// row for Cast"): a program the lowering accepts does not build.
/// Leaf 37VvNc: the lowering now compares a `u8` with an `i8` in one byte
/// (a branch on the `i8`'s sign, then two `u8`s), with no `Cast`.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv114_mixed_compare_u8_i8() {
    must_agree(
        "mixu8i8",
        r"game MixU8I8 { target: dmg, edition: 1 }
var u: u8 = 200
var s: i8 = -1
var w: u8 = 0
var x: u8 = 0
scene S {
  every frame {
    if u > s { w = 1 } else { w = 2 }
    if s < u { x = 3 } else { x = 4 }
    u +%= 1
    s +%= 1
  }
  loop { yield }
}
start S
",
        &ticks(300),
    );
}

/// The same for u16 with i8. Red after leaf 37VvNc, when ldh-gb had no row
/// for any compare wider than a byte; leaf Vr7Xgz compares by the `i8`'s
/// sign, then as two `u16`s (patterns.md Errata 11).
#[test]
fn rv114_mixed_compare_u16_i8() {
    must_agree(
        "mixu16i8",
        r"game MixU16I8 { target: dmg, edition: 1 }
var u: u16 = 65530
var s: i8 = -1
var w: u8 = 0
scene S {
  every frame {
    if u > s { w = 1 } else { w = 2 }
    u +%= 1
    s +%= 1
  }
  loop { yield }
}
start S
",
        &ticks(20),
    );
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv114_start_values() {
    must_agree(
        "starts",
        r"game Starts { target: dmg, edition: 1 }
let K: u8 = 3
let M: i16 = -1000
let J: u8 = 250
var a: i8 = -5
var b: u16 = 300 * 2
var c: u8 = K + 1
var d: i16 = M - 1
var e: u8 = J +% 10
var f: u8 = J +| 10
var g: i8 = -128
var h: u16 = 65535
scene S {
  loop { yield }
}
start S
",
        &ticks(3),
    );
}

#[test]
#[ignore = "pre-release: 600 ticks of gbcli requests, 1.4 s alone"]
fn prerelease_rv114_wait_counts() {
    must_agree(
        "waits",
        r"game Waits { target: dmg, edition: 1 }
var n: u8 = 0
var m: u8 = 0
scene S {
  every frame { m +%= 1 }
  loop {
    wait 256
    n += 1
  }
}
start S
",
        &ticks(600),
    );
}

#[test]
#[ignore = "pre-release: 600 ticks of gbcli requests, 1.3 s alone"]
fn prerelease_rv114_wait_one_and_255() {
    must_agree(
        "waits255",
        r"game Waits255 { target: dmg, edition: 1 }
var n: u8 = 0
var k: u8 = 0
scene S {
  every frame { }
  loop {
    wait 255
    n += 1
    wait 1
    k += 1
  }
}
start S
",
        &ticks(600),
    );
}

/// 04 ▸ 3: `every N` first fires N ticks after its owner starts. The ROM's
/// idle T timer starts at N (ldh-lower program.rs ▸ idle_and_end,
/// `Idle::Timer(n)`; ldh-gb lifecycle.rs stores it) and fires one tick
/// early: `every 1` at tick 0, `every 256` at tick 255; the rearm's period
/// is right. Non-waiting `every N` bodies crashed the lowering before
/// cad9713b, and no order case has an `every N`. rv117_every_n_periods
/// keeps `every 256` in the warm suite.
#[test]
#[ignore = "pre-release: 600 ticks of gbcli requests, 1.3 s alone; rv117_every_n_periods covers every 256 warm"]
fn prerelease_rv114_every_256() {
    must_agree(
        "every256",
        r"game Every256 { target: dmg, edition: 1 }
var n: u8 = 0
var m: u8 = 0
scene S {
  every 256 { n += 1 }
  every 1 { m +%= 1 }
  loop { yield }
}
start S
",
        &ticks(600),
    );
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv114_emit_in_an_entrys_loop() {
    must_agree(
        "emitloop",
        r"game EmitLoop { target: dmg, edition: 1 }
var n: u8 = 0
var p: u8 = 0
var log: u8 = 0
scene S {
  on go {
    while n < 5 {
      emit pong
      n += 1
      wait 1
    }
  }
  on pong { p += 1 }
  every frame { log = p }
  on press a { emit go }
  loop { yield }
}
start S
",
        r#"{"ticks": 20, "keys": [[3, ["a"]], [4, []]], "pokes": []}"#,
    );
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv114_emit_after_a_branch_that_waits() {
    must_agree(
        "emitbranch",
        r"game EmitBranch { target: dmg, edition: 1 }
var c: u8 = 0
var p: u8 = 0
var log: u8 = 0
scene S {
  every frame { log = p }
  on go {
    if c > 0 { wait 2 }
    emit pong
  }
  on pong { p += 1 }
  on press a { emit go }
  on press b { c = 1
    emit go }
  loop { yield }
}
start S
",
        r#"{"ticks": 20, "keys": [[3, ["a"]], [4, []], [8, ["b"]], [9, []]], "pokes": []}"#,
    );
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv114_break_out_of_suspend_in_while() {
    must_agree(
        "suspbreak",
        r"game SuspBreak { target: dmg, edition: 1 }
var n: u8 = 0
var m: u8 = 0
scene S {
  every frame { m +%= 1 }
  loop {
    while true {
      suspend others {
        n += 1
        if n > 2 { break }
        yield
      }
      yield
    }
    yield
  }
}
start S
",
        &ticks(20),
    );
}

/// An `every N` whose body waits: the interpreter keeps the timer's phase
/// (04 ▸ 3, Revisions 72 and 122: it counts from when the firing came
/// due), so `every 3 { …; wait 1; … }` fires at ticks 3, 6, 9. On the ROM
/// `n` differs in 19 of 30 records, where F1's one-tick shift alone would
/// differ in about 10: the period differs too. Inferred mechanism: the
/// trail has one T record for both the body's `wait` and the trigger, and
/// rearms only at the body's end (`EndAction::Rearm`), so the period is N
/// plus the body's waits. Rewritten by leaf 37VvNc: one T record cannot
/// hold the trigger's phase beside the body's wait and patterns.md has no
/// row for two, so the lowering refused such a trail by name. Leaf dgUmo2
/// keeps the phase in a counter of the owner's (question 809 (a)): the
/// probe must agree.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv114_every_3_with_a_waiting_body() {
    must_agree(
        "every3w",
        r"game Every3W { target: dmg, edition: 1 }
var n: u8 = 0
var k: u8 = 0
scene S {
  every 3 {
    n += 1
    wait 1
    k += 1
  }
  loop { yield }
}
start S
",
        &ticks(30),
    );
}

#[test]
fn rv114_actor_field_starts() {
    must_agree(
        "fieldstarts",
        r"game FieldStarts { target: dmg, edition: 1 }
let K: u8 = 7
let NEG: i8 = -3
var got: u8 = 0
var gi: i8 = 0
actor A 8x8 {
  a: u8 = K * 2
  b: i8 = NEG - 1
  every frame {
    got = a
    gi = b
  }
}
scene S {
  w: u16 = 1000 + 24
  spawn A
  loop { yield }
}
start S
",
        &ticks(5),
    );
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv114_owner_test_on_a_second_site() {
    must_agree(
        "owner2",
        r"game Owner2 { target: dmg, edition: 1 }
var gy: u8 = 0
var sus: u8 = 0
actor W 8x8 {
  lead: bool = false
  on go {
    if lead {
      suspend others { yield }
      suspend others { wait 3 }
      sus += 1
      lead = false
    } else {
      yield
      gy += 1
      yield
      gy += 1
    }
  }
}
pool ws: W[2]
scene F {
  on press a { emit go }
  spawn W(lead: false) in ws
  spawn W(lead: true) in ws
  loop { yield }
}
start F
",
        r#"{"ticks": 14, "keys": [[2, ["a"]], [3, []]], "pokes": []}"#,
    );
}
