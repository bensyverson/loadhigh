//! Review rv113's probes of ldh-gb (commit 79b0a330): small programs
//! outside the 19 order cases, lowered, emitted, built through gbcli and
//! compared with the interpreter as built_roms.rs does. Each probe asserts
//! the behavior the language requires, so a red probe is a finding.

use ldh_ir::Input;
use ldh_oracle::compare;
use ldh_oracle::gbcli::{Plan, Serve, Symbols, run_rom};

use crate::built_roms::build;
use crate::support::{Case, gbcli, interpret, workdir};

/// What became of a probe program.
// The refusal texts are read only through Debug, in a failing probe's message.
#[derive(Debug)]
#[allow(dead_code)]
pub(crate) enum Outcome {
    /// No gbcli or RGBDS here.
    Skipped,
    /// ldh-lower refused it.
    Unlowered(String),
    /// ldh-gb refused it.
    Unemitted(String),
    /// Built and compared: the verdict's text, empty when it agrees.
    Compared(String),
}

pub(crate) fn run(name: &str, source: &str, input: &str) -> Outcome {
    let Some(bin) = gbcli() else {
        return Outcome::Skipped;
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
        Err(e) => return Outcome::Unlowered(e.to_string()),
    };
    let asm = match ldh_gb::emit(&lir) {
        Ok(a) => a,
        Err(e) => return Outcome::Unemitted(e.to_string()),
    };
    let layout = ldh_lower::layout_map(&lir);
    let work = workdir("rv113", name);
    let Some(rom) = build(&bin, &work, name, &asm) else {
        return Outcome::Skipped;
    };
    let sym = std::fs::read_to_string(rom.with_extension("sym")).expect("the ROM's .sym");
    let plan = Plan::new(&layout, &Symbols::parse(&sym)).expect("the lowered layout");
    let input = Input::from_json(input).unwrap();
    let mut serve =
        Serve::start(&bin, &work, Some((&format!("rv113-{name}"), &rom))).expect("gbcli serve");
    let records = match run_rom(&mut serve, &plan, &input) {
        Ok(r) => r,
        Err(e) => return Outcome::Compared(format!("the ROM did not run: {e}")),
    };
    let c = Case {
        name: name.into(),
        program: name.into(),
        input,
        layout,
    };
    let v = compare(&interpret(&c, source), &records, &plan.scope(), "rom");
    assert!(v.fields > 0, "{name}: nothing compared");
    Outcome::Compared(if v.agrees() {
        String::new()
    } else {
        v.to_string()
    })
}

/// The probe must build and agree; a refusal is reported as such.
pub(crate) fn must_agree(name: &str, source: &str, input: &str) {
    match run(name, source, input) {
        Outcome::Skipped => eprintln!("skipped {name}: no gbcli or RGBDS"),
        Outcome::Compared(v) => assert!(v.is_empty(), "{name} diverges:\n{v}"),
        other => panic!("{name}: {other:?}"),
    }
}

/// Built-or-refused: a refusal passes, a built ROM must agree.
fn agree_or_refuse(name: &str, source: &str, input: &str) {
    match run(name, source, input) {
        Outcome::Compared(v) => assert!(v.is_empty(), "{name} diverges:\n{v}"),
        other => eprintln!("{name}: {other:?}"),
    }
}

pub(crate) const TEN: &str = r#"{"ticks": 10, "keys": [], "pokes": []}"#;
pub(crate) const PRESS_A: &str = r#"{"ticks": 12, "keys": [[3, ["a"]], [4, []]], "pokes": []}"#;

/// Bin's `hT0 + 7` scratch (code.rs ▸ bin, a Base/Saved/Tmp right
/// operand) is also the eighth temporary, so `t7 + f` reads `f + f`.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv113_eighth_temporary_survives_a_bin_with_an_addressed_operand() {
    must_agree(
        "t7",
        r"game T7 { target: dmg, edition: 1 }
var v: u8 = 5
var w: u8 = 0
scene S {
  f: u8 = 1
  every frame { w = ((((((((v + 1) + f) + f) + f) + f) + f) + f) + f) + f }
  loop { yield }
}
start S
",
        TEN,
    );
}

/// A `let` lives in an `hT` temporary; an `emit` is a call whose handler
/// uses the same temporaries (patterns.md §1: a tmp is never live across
/// a call).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv113_a_local_survives_an_emit() {
    must_agree(
        "letemit",
        r"game LetEmit { target: dmg, edition: 1 }
var v: u8 = 5
var w: u8 = 0
var z: u8 = 0
actor A 8x8 {
  on ping { z = (v + 2) + 1 }
}
scene S {
  every frame {
    let n = v + 1
    emit ping
    w = n
  }
  spawn A
  loop { yield }
}
start S
",
        TEN,
    );
}

/// F1 pushes DE; a `goto` in the body ends the script with `ret`, which
/// pops the pushed base as its return address.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv113_goto_in_a_for_body() {
    agree_or_refuse(
        "forgoto",
        r"game ForGoto { target: dmg, edition: 1 }
var n: u8 = 0
actor B 8x8 {
  every frame { n += 1 }
}
pool bs: B[2]
scene S {
  on press a {
    for b in bs { goto T }
  }
  spawn B in bs
  loop { yield }
}
scene T {
  loop { yield }
}
start S
",
        PRESS_A,
    );
}

/// `break` in a `for` inside a `while`: lowering's loop stack has no
/// entry for the `for`, and F1's pushed base is never popped. Rewritten
/// by leaf 37VvNc: since review rv112's fix (06 Revision 111 (4)) the
/// lowering refused a `break` or `continue` in a `for` body by name, and
/// the probe asserted that refusal. Leaf s0NPO7 lowers it (the break
/// restores the saved base, then leaves the walk), so the probe asserts
/// agreement again.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv113_break_in_a_for_body_inside_a_while() {
    must_agree(
        "forbreak",
        r"game ForBreak { target: dmg, edition: 1 }
var c: u8 = 0
var n: u8 = 0
actor B 8x8 {
  every frame { n += 1 }
}
pool bs: B[2]
scene S {
  spawn B in bs
  loop {
    c = 0
    while c < 3 {
      for b in bs { break }
      c += 1
      yield
    }
    yield
  }
}
start S
",
        TEN,
    );
}

/// K3's spawn keeps the new slot on the stack across each argument's
/// load, so an owner field read through the saved base (F1's `pop hl` /
/// `push hl`) reads the new slot instead.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv113_spawn_in_a_for_body_with_an_owner_field_argument() {
    must_agree(
        "forspawn",
        r"game ForSpawn { target: dmg, edition: 1 }
var got: u8 = 0
actor M 8x8 {
  id: u8 = 0
  every frame { got = id }
}
actor N 8x8 {
  every frame { }
}
pool src: N[1]
pool dst: M[1]
actor C 8x8 {
  k: u8 = 9
  on press a {
    for m in src { spawn M(id: k) in dst }
  }
}
scene S {
  spawn N in src
  spawn C
  loop { yield }
}
start S
",
        PRESS_A,
    );
}

/// The control for the probe above: the same spawn outside a `for`,
/// where the owner field is a Base operand.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv113_control_spawn_with_an_owner_field_argument() {
    must_agree(
        "spawnctl",
        r"game SpawnCtl { target: dmg, edition: 1 }
var got: u8 = 0
actor M 8x8 {
  id: u8 = 0
  every frame { got = id }
}
actor N 8x8 {
  every frame { }
}
pool src: N[1]
pool dst: M[1]
actor C 8x8 {
  k: u8 = 9
  on press a { spawn M(id: k) in dst }
}
scene S {
  spawn N in src
  spawn C
  loop { yield }
}
start S
",
        PRESS_A,
    );
}

/// A spawn's `pos` from a `px` variable and a constant: three bytes each.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv113_spawn_pos_from_a_px_variable() {
    agree_or_refuse(
        "spawnpos",
        r"game SpawnPos { target: dmg, edition: 1 }
var v: px = 40
actor M 8x8 {
  every frame { v += 1 }
}
scene S {
  spawn M(pos: (v, 3))
  loop { yield }
}
start S
",
        TEN,
    );
}

/// Not ldh-gb's: two pools of one kind. The trace's ActorRecord names an
/// actor by kind and slot within its pool, no pool, so both pools' slot 0
/// read as `actors.M[0]` on the interpreter's side, while the lowered
/// layout numbers the second pool's slot `M[1]`: the comparison of such a
/// program is meaningless either way (it diverges here on agreeing code).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv113_two_pools_of_one_kind_compare() {
    must_agree(
        "twopools",
        r"game TwoPools { target: dmg, edition: 1 }
actor M 8x8 {
  id: u8 = 0
}
pool src: M[1]
pool dst: M[1]
scene S {
  on press a { spawn M(id: 9) in dst }
  spawn M(id: 1) in src
  loop { yield }
}
start S
",
        PRESS_A,
    );
}

/// K8 raise's pooled compare reads `wEmitter`, which EmitPlace fills from
/// `DE`; in a `for` body `DE` is the item, not the emitting owner.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv113_raise_from_an_emit_in_a_for_body() {
    agree_or_refuse(
        "forraise",
        r"game ForRaise { target: dmg, edition: 1 }
var a: u8 = 0
var b: u8 = 0
actor K 8x8 {
  id: u8 = 0
  on press a {
    if id == 0 {
      for o in ks {
        if o.id == 1 { emit go }
      }
    }
  }
  on go {
    wait 2
    if id == 0 { a += 1 } else { b += 1 }
  }
}
pool ks: K[2]
scene S {
  spawn K(id: 0) in ks
  spawn K(id: 1) in ks
  loop { yield }
}
start S
",
        PRESS_A,
    );
}

/// §5's signed compares at the ends of i8, against constants and each
/// other (Errata 1's bias).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv113_signed_compares_at_the_edges() {
    must_agree(
        "i8cmp",
        r"game I8Cmp { target: dmg, edition: 1 }
var lo: i8 = -128
var hi: i8 = 127
var s: i8 = -3
var n: u8 = 0
var m: u8 = 0
var k: u8 = 0
var j: u8 = 0
scene S {
  every frame {
    s += 1
    if lo < hi { n += 1 }
    if hi <= lo { n += 100 }
    if s < 0 { m += 1 }
    if s >= -1 { k += 1 }
    if s > lo { j += 1 }
    if s <= -128 { j += 50 }
    if hi > 126 { k += 0 }
    if s > 127 { j += 100 }
  }
  loop { yield }
}
start S
",
        TEN,
    );
}

/// The control for the raise probe: the same emit outside a `for`.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv113_control_raise_from_an_emit() {
    must_agree(
        "raisectl",
        r"game RaiseCtl { target: dmg, edition: 1 }
var a: u8 = 0
var b: u8 = 0
actor K 8x8 {
  id: u8 = 0
  on press a {
    if id == 0 { emit go }
  }
  on go {
    wait 2
    if id == 0 { a += 1 } else { b += 1 }
  }
}
pool ks: K[2]
scene S {
  spawn K(id: 0) in ks
  spawn K(id: 1) in ks
  loop { yield }
}
start S
",
        PRESS_A,
    );
}

/// State past $CFFF: ldh-lower places the union anywhere below $E000
/// (memory.rs), and 06 ▸ Memory layout keeps the top 256 bytes for the
/// stack, which runtime.asm starts at $E000; ldh-gb declares every state
/// section `WRAM0[addr]`. Reshaped by leaf 37VvNc: the review's program
/// (two pools of 200 slots) now links its state, and then overflows ROM0
/// with its per-slot code (code banking is not built, 06 ▸ Banking), a
/// separate gap; 150 slots of a 32-byte record reach past $D000 in 2
/// pools' worth less code.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv113_state_past_the_first_wram_bank() {
    agree_or_refuse(
        "bigstate",
        r"game BigState { target: dmg, edition: 1 }
var n: u8 = 0
actor P 8x8 {
  a: u16 = 1
  b: u16 = 2
  c: u16 = 3
  d: u16 = 4
  e: u16 = 5
  f: u16 = 6
  g: u16 = 7
  h: u16 = 8
  i: u16 = 9
  every frame { n += 1 }
}
pool ps: P[150]
scene S {
  spawn P in ps
  spawn P in ps
  loop { yield }
}
start S
",
        TEN,
    );
}

/// Phase 4 tests both slots once per side (lifecycle.rs ▸ phase4), not
/// before each `on hit` handler of the side, so a handler that kills its
/// owner is followed by the owner's next `on hit` handler on the same pair;
/// a killed actor "is entered by nothing" (ldh-interp memory.rs ▸ Actor).
#[test]
fn rv113_a_second_on_hit_after_the_first_kills() {
    must_agree(
        "hitkill",
        r"game HitKill { target: dmg, edition: 1 }
var n: u8 = 0
actor H 8x8 {
  on hit J as j { kill }
  on hit J as j { n += 1 }
}
actor J 8x8 {
  every frame { }
}
scene S {
  spawn H
  spawn J
  loop { yield }
}
start S
",
        TEN,
    );
}
