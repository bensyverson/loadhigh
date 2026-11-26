//! Review rv164's probes of `match` lowered as a compare chain (88a9de09)
//! and a scene's `voices` on the ROM (386a0dae).

use crate::rv114_probes::{agrees_or_is_refused, must_agree, ticks};

/// Table rows as patterns, negative `i8` literals, a script binder read
/// after its arm's wait and after a proc call, and a scrutinee that is a
/// `let` local.
const MATCH_MIX: &str = r#"game Rv164Match { target: dmg, edition: 1 }
record R { a: u8 }
table tb: R (a) {
  X: 10
  Y: 20
  Z: 30
}
var s: i8 = -4
var n: u8 = 0
var a: u8 = 0
var b: u8 = 0
var c: u8 = 0
var d: u8 = 0
var junk: u8 = 0
proc churn(x: u8) {
  let p = x *% 3
  let q = p +% 7
  junk = q +% p
}
scene S {
  every frame {
    match (n % 3) *% 10 +% 10 {
      10 => { a += 1 }
      30 => { a += 4 }
      _ => { a += 2 }
    }
    match s {
      0 => { b += 1 }
      v if v < -2 => { b += 2 }
      127 => { b += 3 }
      _ => { b += 5 }
    }
    match n % 5 {
      k => { churn(n); c +%= k }
    }
    s +%= 1
    n += 1
  }
  loop {
    let h = n % 3
    match h {
      0 => { yield }
      m => { d +%= m; yield; d +%= 1 }
    }
    yield
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv164_match_rows_negatives_and_binders_across_waits() {
    must_agree("rv164-match-mix", MATCH_MIX, &ticks(40));
}

/// A guard that fails falls to the next arm, whose test re-reads the
/// held scrutinee; the guard writes nothing but calls a `fn` that has its
/// own `match`, so its temporaries could clobber the held leaves.
const MATCH_GUARD_CALL: &str = r#"game Rv164Guard { target: dmg, edition: 1 }
var n: u8 = 0
var a: u8 = 0
var w: u16 = 0
fn big(x: u8) -> bool {
  match x % 4 {
    0 => { return false }
    1 => { return x > 9 }
    _ => { return false }
  }
}
scene S {
  every frame {
    match (n *% 7) +% 3 {
      x if big(x) => { a +%= x }
      x if big(x +% 1) => { a +%= 2 }
      3 => { a +%= 3 }
      x => { a +%= x / 2 }
    }
    match w {
      0 => { w = 300 }
      300 => { w = 1 }
      1 => { w = 256 }
      256 => { w = 44 }
      _ => { w = 0 }
    }
    n += 1
  }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv164_match_guard_calls_a_matching_fn() {
    must_agree("rv164-match-guard", MATCH_GUARD_CALL, &ticks(40));
}

/// A `match` on an actor's optional field read through a reference: the
/// interpreter's none matches no constant arm. Built or refused by name.
const MATCH_OPTIONAL: &str = r#"game Rv164Opt { target: dmg, edition: 1 }
enum K { one, two }
var n: u8 = 0
var a: u8 = 0
actor Bit 8x8 {
  k: K = .two
  loop { yield }
}
pool bits: Bit[2]
var r: Bit? = none
scene S {
  every frame {
    match r?.k {
      .one => { a += 1 }
      _ => { a += 2 }
    }
    if n == 3 { r = spawn Bit() in bits }
    n += 1
  }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv164_match_on_an_optional_chain() {
    agrees_or_is_refused("rv164-match-opt", MATCH_OPTIONAL, &ticks(10), "");
}

/// Table rows as patterns, on a row-typed `let`: built and agreeing, or
/// refused by name.
const MATCH_ROWS: &str = r#"game Rv164Rows { target: dmg, edition: 1 }
record R { a: u8 }
table tb: R (a) {
  X: 10
  Y: 20
  Z: 30
}
var a: u8 = 0
var n: u8 = 0
proc see(r: tb.Row) {
  match r {
    .X => { a += 1 }
    .Y => { a += 2 }
    .Z => { a += 4 }
  }
}
scene S {
  every frame {
    if n % 2 == 0 { see(.Z) } else { see(.X) }
    n += 1
  }
  loop { yield }
}
start S
"#;

#[test]
fn rv164_match_on_table_rows() {
    agrees_or_is_refused("rv164-match-rows", MATCH_ROWS, &ticks(10), "");
}

/// A script binder read after its arm's wait: refused by name ("a local
/// live across a wait"), not lowered wrong.
const MATCH_BINDER_WAIT: &str = r#"game Rv164BWait { target: dmg, edition: 1 }
var n: u8 = 0
var d: u8 = 0
scene S {
  every frame { n += 1 }
  loop {
    match n % 3 {
      0 => { yield }
      m => { yield; d +%= m }
    }
    yield
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv164_match_binder_read_after_a_wait() {
    agrees_or_is_refused(
        "rv164-match-bwait",
        MATCH_BINDER_WAIT,
        &ticks(20),
        "live across a wait",
    );
}

// ---- voices in a banked game ------------------------------------------

mod banked {
    use std::collections::BTreeMap;
    use std::path::Path;

    use ldh_gb::{BankPlan, Place, Unit};
    use ldh_ir::Input;
    use ldh_ir::lir::Program;
    use ldh_oracle::compare;
    use ldh_oracle::gbcli::{Plan, Serve, Symbols, run_rom};

    use crate::built_roms::build;
    use crate::support::{Case, gbcli, interpret, workdir};

    fn lowered(name: &str, source: &str) -> Program {
        let parses = vec![ldh_syntax::check(&format!("{name}.ldh"), source)];
        assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
        let checked = ldh_check::check(&parses);
        let lir = ldh_lower::lower(&checked).unwrap_or_else(|e| panic!("{name}: {e}"));
        crate::built_roms::optimized(lir)
    }

    fn diverges(
        bin: &Path,
        work: &Path,
        name: &str,
        source: &str,
        lir: &Program,
        rom: &Path,
        input: &Input,
    ) -> Option<String> {
        let layout = ldh_lower::layout_map(lir);
        let sym = std::fs::read_to_string(rom.with_extension("sym")).expect("the ROM's .sym");
        let plan = Plan::new(&layout, &Symbols::parse(&sym)).expect("the lowered layout");
        let mut serve =
            Serve::start(bin, work, Some((&format!("rv164-{name}"), rom))).expect("gbcli serve");
        let records = match run_rom(&mut serve, &plan, input) {
            Ok(r) => r,
            Err(e) => return Some(format!("the ROM did not run: {e:?}")),
        };
        let c = Case {
            name: name.into(),
            program: name.into(),
            input: input.clone(),
            layout,
        };
        let v = compare(&interpret(&c, source), &records, &plan.scope(), "rom");
        assert!(v.fields > 0, "{name}: nothing compared");
        (!v.agrees()).then(|| format!("{v}"))
    }

    /// Scripts and scene banks in `script_bank`, routines in
    /// `routine_bank`, tables in ROM0.
    fn plan_all(p: &Program, script_bank: u16, routine_bank: u16) -> BankPlan {
        let mut places = BTreeMap::new();
        for s in 0..p.scripts.len() {
            places.insert(Unit::Script(s), Place::Bank(script_bank));
        }
        for r in 0..p.routines.len() {
            places.insert(Unit::Routine(r), Place::Bank(routine_bank));
        }
        BankPlan {
            scene_banks: vec![script_bank; p.scenes.len()],
            places,
            used: Vec::new(),
        }
    }

    const QUIET: &str = r"game Quiet { target: dmg, edition: 1 }
use std.sound
var n: u8 = 0
scene A {
  voices pulse1, noise
  every frame {
    n +%= 1
    if n == 2 { sound.pulse(.one, sound.Tone(), sound.pitch(36)) }
    if n == 3 { goto B }
    if n == 9 { goto A }
  }
  loop { yield }
}
scene B {
  voices wave
  every frame {
    n +%= 1
    if n == 6 { goto B }
    if n == 7 { goto A }
  }
  loop { yield }
}
start A
";

    /// The scene-start stops are a routine (`Sound::voices`) the bank plan
    /// may place in a switchable bank like any other (bank_plan.rs: ROM0
    /// while it has room, largest first), but sound.rs ▸ scene_start calls
    /// its label directly, not through `routine_target`'s trampoline as
    /// SoundPublish calls the effect player; at that point the new scene's
    /// bank is mapped (lifecycle.rs ▸ scene_start), not the routine's.
    #[test]
    #[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
    fn prerelease_rv164_banked_scene_start_stops_reach_their_bank() {
        let p = lowered("vbank", QUIET);
        let voices = p
            .sound
            .as_ref()
            .and_then(|s| s.voices)
            .expect("scenes own voices");
        let plan = plan_all(&p, 2, 3);
        assert_eq!(plan.place(Unit::Routine(voices)), Place::Bank(3));
        let asm = ldh_gb::emit_banked(&p, &plan).expect("banked assembly");
        let through = asm.contains(&format!("call Far{voices}"));
        let Some(bin) = gbcli() else {
            assert!(through, "the stops are called directly into bank 3");
            return;
        };
        let work = workdir("rv164", "vbank");
        let Some(rom) = build(&bin, &work, "vbank", &asm) else {
            return;
        };
        let input = Input::from_json(r#"{"ticks": 14, "keys": [], "pokes": []}"#).unwrap();
        let v = diverges(&bin, &work, "vbank", QUIET, &p, &rom, &input);
        assert!(
            through && v.is_none(),
            "through its trampoline: {through}; diverges:\n{}",
            v.unwrap_or_default()
        );
    }

    /// The control: the same game with the routines in the scenes' own
    /// bank, so the direct call happens to land, agrees.
    #[test]
    #[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
    fn prerelease_rv164_banked_scene_start_stops_in_the_scenes_bank_agree() {
        let p = lowered("vbank2", QUIET);
        let plan = plan_all(&p, 2, 2);
        let asm = ldh_gb::emit_banked(&p, &plan).expect("banked assembly");
        let Some(bin) = gbcli() else {
            return;
        };
        let work = workdir("rv164", "vbank2");
        let Some(rom) = build(&bin, &work, "vbank2", &asm) else {
            return;
        };
        let input = Input::from_json(r#"{"ticks": 14, "keys": [], "pokes": []}"#).unwrap();
        if let Some(v) = diverges(&bin, &work, "vbank2", QUIET, &p, &rom, &input) {
            panic!("diverges:\n{v}");
        }
    }
}
