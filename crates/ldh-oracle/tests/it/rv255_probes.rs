//! Review rv255 of c7c6539a (task sharing): agreement probes with the
//! threshold forced to 0, each asserting its tasks were shared so a fall
//! back to copying cannot pass for agreement.

use ldh_ir::Input;
use ldh_oracle::compare;
use ldh_oracle::gbcli::{Plan, Serve, Symbols, run_rom};

use crate::built_roms::build;
use crate::support::{Case, gbcli, interpret, workdir};

fn keys(ticks: u32, keys: &str) -> String {
    format!(r#"{{"ticks": {ticks}, "keys": [{keys}], "pokes": []}}"#)
}

fn shared_agrees(name: &str, source: &str, input: &str, shared: &[(&str, usize)]) {
    let Some(bin) = gbcli() else {
        eprintln!("skipped {name}: no gbcli");
        return;
    };
    let file = format!("{name}.ldh");
    let parses = vec![ldh_syntax::check(&file, source)];
    assert!(
        parses[0].errors().is_empty(),
        "{name}: {:?}",
        parses[0].errors()
    );
    let checked = ldh_check::check(&parses);
    let errs: Vec<_> = (checked.diagnostics.iter())
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| format!("{:?} {}", d.code, d.message))
        .collect();
    assert!(errs.is_empty(), "{name}: checker errors {errs:?}");
    let options = ldh_lower::Options { share_ops: 0 };
    let lir = ldh_lower::lower_with_options(&checked, &ldh_lower::HostArt::default(), &options)
        .unwrap_or_else(|e| panic!("{name}: {e}"));
    for &(task, n) in shared {
        let suffix = format!("_{task}");
        let frames = (lir.memory.symbols.iter())
            .filter(|s| s.name.starts_with("wTask") && s.name.ends_with(&suffix))
            .count();
        assert_eq!(frames, n, "{name}: {task}'s frames");
    }
    let lir = crate::built_roms::optimized(lir);
    let asm = ldh_gb::emit(&lir).unwrap_or_else(|e| panic!("{name}: {e}"));
    let layout = ldh_lower::layout_map(&lir);
    let work = workdir("rv255", name);
    let Some(rom) = build(&bin, &work, name, &asm) else {
        eprintln!("skipped {name}: no RGBDS");
        return;
    };
    let sym = std::fs::read_to_string(rom.with_extension("sym")).expect("the ROM's .sym");
    let plan = Plan::new(&layout, &Symbols::parse(&sym)).expect("the lowered layout");
    let input = Input::from_json(input).unwrap();
    let mut serve =
        Serve::start(&bin, &work, Some((&format!("rv255-{name}"), &rom))).expect("gbcli serve");
    let records = run_rom(&mut serve, &plan, &input).expect("the ROM runs");
    let case = Case {
        name: name.into(),
        program: name.into(),
        input,
        layout,
    };
    let v = compare(&interpret(&case, source), &records, &plan.scope(), "rom");
    assert!(v.fields > 0, "{name}: nothing compared");
    assert!(v.agrees(), "{name} diverges:\n{v}");
}

/// A shared task with a path that returns before any wait, its value
/// read, caller locals held across both kinds of return, at the trail's
/// turn and in a `when` handler's entry (the nested turn).
const NOW: &str = r#"game Rv255Now { target: dmg, edition: 1 }
var a: u8 = 0
var b: u8 = 0
var c: u16 = 0
var h: u16 = 0
task maybe(go: bool, by: u8) -> u8 {
  if !go { return by + 1 }
  wait 2
  a = (a + by) % 50
  return a
}
scene S {
  when b == 2 {
    let k = b + 5
    let v = await maybe(false, k)
    h = h * 3 + v as u16 + k as u16
    let w = await maybe(false, v)
    h = h * 3 + w as u16 + k as u16
    let z = await maybe(true, w)
    h = (h * 3 + z as u16 + k as u16) % 9973
  }
  loop {
    let k = b + 3
    let v = await maybe(false, k)
    c = (c * 3 + v as u16 + k as u16) % 9973
    let w = await maybe(true, v)
    c = (c * 3 + w as u16 + k as u16) % 9973
    b = (b + 1) % 7
    let z = await maybe(false, w)
    c = (c * 3 + z as u16 + k as u16) % 9973
    yield
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv255_a_shared_task_returning_at_once_keeps_the_callers_locals() {
    shared_agrees("now", NOW, &keys(40, ""), &[("maybe", 2)]);
}

/// A `goto` from a caller race's later branch while the shared body
/// waits at a later site: both `finally` bodies run, innermost first.
const GOTO: &str = r#"game Rv255Goto { target: dmg, edition: 1 }
var f: u16 = 0
task hold(by: u8) {
  race {
    wait 5
  } with {
    wait 9
  } finally {
    f = (f * 3 + by as u16) % 9973
  }
}
scene S {
  await hold(1)
  race {
    await hold(2)
  } with {
    wait 3
    goto T
  } finally {
    f = (f * 3 + 9) % 9973
  }
}
scene T {
  await hold(4)
  await hold(5)
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv255_a_goto_from_a_later_branch_aborts_a_shared_body() {
    shared_agrees("goto", GOTO, &keys(30, ""), &[("hold", 2)]);
}

/// The walk order of a shared body's race records against the callers'
/// later branches, which every tick write an order-dependent sum: the
/// first site at top level, later sites in a race and two races deep.
const ORDER_A: &str = r#"game Rv255OrderA { target: dmg, edition: 1 }
var a: u16 = 0
task t(k: u8) {
  race {
    wait 4
  } with {
    loop {
      a = (a * 3 + k as u16) % 9973
      yield
    }
  }
}
scene S {
  await t(1)
  race {
    await t(2)
  } with {
    loop {
      a = (a * 3 + 7) % 9973
      yield
    }
  }
  race {
    race {
      await t(3)
    } with {
      loop {
        a = (a * 3 + 5) % 9973
        yield
      }
    }
  } with {
    loop {
      a = (a * 3 + 8) % 9973
      yield
    }
  }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv255_shared_records_walk_in_the_interpreters_order_first_site_outside() {
    shared_agrees("order-a", ORDER_A, &keys(24, ""), &[("t", 1)]);
}

/// The same with the first site two races deep and the later ones
/// outside it.
const ORDER_B: &str = r#"game Rv255OrderB { target: dmg, edition: 1 }
var a: u16 = 0
task t(k: u8) {
  race {
    wait 4
  } with {
    loop {
      a = (a * 3 + k as u16) % 9973
      yield
    }
  }
}
scene S {
  race {
    race {
      await t(3)
    } with {
      loop {
        a = (a * 3 + 5) % 9973
        yield
      }
    }
  } with {
    loop {
      a = (a * 3 + 8) % 9973
      yield
    }
  }
  race {
    await t(2)
  } with {
    loop {
      a = (a * 3 + 7) % 9973
      yield
    }
  }
  await t(1)
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv255_shared_records_walk_in_the_interpreters_order_first_site_deep() {
    shared_agrees("order-b", ORDER_B, &keys(24, ""), &[("t", 1)]);
}

/// A shared task awaited inside a shared task, both with a `finally`, at
/// sites in an outer race won while the inner body waits, and a kill of
/// the one-slot actor while both bodies wait: the bodies' `finally`s run
/// innermost first, then the caller's.
const DEEP: &str = r#"game Rv255Deep { target: dmg, edition: 1 }
var f: u16 = 0
var g: u16 = 0
task inner(k: u8) {
  race {
    wait 6
  } with {
    wait 20
  } finally {
    f = (f * 3 + k as u16) % 9973
  }
}
task outer(k: u8) {
  race {
    await inner(k)
    await inner(k + 1)
  } with {
    wait 30
  } finally {
    f = (f * 3 + 40 + k as u16) % 9973
  }
}
actor M 8x8 {
  on press a { kill }
  await outer(1)
  race {
    await outer(2)
  } with {
    wait 4
  } finally {
    f = (f * 3 + 90) % 9973
  }
  await inner(7)
  await outer(3)
  loop { yield }
}
scene S {
  every frame { g += 1 }
  spawn M
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv255_nested_shared_bodies_abort_innermost_first() {
    shared_agrees(
        "deep",
        DEEP,
        &keys(60, r#"[36, ["a"]], [37, []]"#),
        &[("inner", 1), ("outer", 1)],
    );
}

/// A `par` with a `finally` in a shared body, sites inside a race won
/// by its later branch mid-par and outside.
const PAR: &str = r#"game Rv255Par { target: dmg, edition: 1 }
var a: u8 = 0
var b: u8 = 0
var f: u16 = 0
task both(by: u8) -> u8 {
  par {
    wait 2
    a = (a + by) % 90
  } with {
    wait 3
    b = (b + by) % 90
  } finally {
    f = (f * 3 + by as u16) % 9973
  }
  return (a + b) % 90
}
scene S {
  let x = await both(1)
  a = (a + x) % 90
  race {
    let y = await both(2)
    b = (b + y) % 90
  } with {
    wait 2
  }
  let z = await both(3)
  a = (a + z) % 90
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv255_a_par_in_a_shared_body_agrees() {
    shared_agrees("par", PAR, &keys(20, ""), &[("both", 1)]);
}

/// The RPG's `msg` shape: a race of `say` and a wait, three sites, one
/// around a template with a hole, one inside a race the caller's later
/// branch wins mid-say, then awaited again.
const SAY: &str = r#"game Rv255Say { target: dmg, edition: 1 }
var n: u8 = 3
var g: u8 = 0
task msg(t: text) {
  race { await say t } with { wait 12 }
}
scene S {
  messages rows 4 at row 14
  await msg("HELLO")
  race {
    await msg("N IS {n}")
  } with {
    wait 3
    g += 1
  }
  await msg("BYE {g}")
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv255_the_msg_shape_shared_agrees() {
    shared_agrees("say", SAY, &keys(50, ""), &[("msg", 1)]);
}

/// A shared task's sites both in the caller's own code and in a copied
/// task's body, the copy inside a race whose later branch wins while the
/// shared body (walked at its first site, outside) waits in it.
const THROUGH: &str = r#"game Rv255Through { target: dmg, edition: 1 }
var f: u16 = 0
task inner(k: u8) {
  race {
    wait 5
  } with {
    wait 20
  } finally {
    f = (f * 3 + k as u16) % 9973
  }
}
task once() {
  await inner(4)
}
scene S {
  await inner(1)
  race {
    await once()
  } with {
    wait 2
  } finally {
    f = (f * 3 + 50) % 9973
  }
  await inner(2)
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv255_a_race_around_a_copy_holding_a_shared_site_aborts_the_body() {
    shared_agrees(
        "through",
        THROUGH,
        &keys(30, ""),
        &[("inner", 1), ("once", 1)],
    );
}

/// A site after a `goto`, which never runs: its continuation is named
/// only by the body's exit test.
const DEAD: &str = r#"game Rv255Dead { target: dmg, edition: 1 }
var a: u8 = 0
task bump(by: u8) {
  wait 1
  a += by
}
scene S {
  await bump(1)
  await bump(2)
  if a > 0 { goto T }
  await bump(3)
  a += 9
  loop { yield }
}
scene T {
  await bump(4)
  await bump(5)
  loop { yield }
}
start S
"#;

#[test]
fn rv255_a_site_after_a_goto_agrees() {
    shared_agrees("dead", DEAD, &keys(20, ""), &[("bump", 2)]);
}

/// The main trail inside a shared body while a `when` handler and an
/// actor's script await the same task, each a pair of its own.
const MANY: &str = r#"game Rv255Many { target: dmg, edition: 1 }
var a: u16 = 0
var f: u16 = 0
var t: u8 = 0
task slow(by: u8) {
  race {
    wait 5
    a = (a * 3 + by as u16) % 9973
  } with {
    wait 7
  } finally {
    f = (f * 3 + by as u16) % 9973
  }
}
actor M 8x8 {
  await slow(30)
  await slow(31)
  loop { yield }
}
scene S {
  every frame { t += 1 }
  when t == 3 {
    await slow(10)
    await slow(20)
  }
  spawn M
  await slow(1)
  await slow(2)
  await slow(3)
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv255_three_trails_share_one_task_at_once() {
    shared_agrees("many", MANY, &keys(30, ""), &[("slow", 3)]);
}

/// A race around a later site won while the shared body's later branch
/// writes every tick: the win must null that branch's record, so the
/// writes stop (the record was walked at the first site, outside).
const STALE: &str = r#"game Rv255Stale { target: dmg, edition: 1 }
var a: u16 = 0
var g: u8 = 0
task t(k: u8) {
  race {
    wait 6
  } with {
    loop {
      a = (a * 3 + k as u16) % 9973
      yield
    }
  }
}
task once() {
  await t(4)
}
scene S {
  await t(1)
  race {
    await t(2)
  } with {
    wait 2
  }
  g = 1
  wait 5
  race {
    await once()
  } with {
    wait 2
  }
  g = 2
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv255_a_race_won_around_a_later_site_stops_the_shared_bodys_branch() {
    shared_agrees("stale", STALE, &keys(30, ""), &[("t", 1), ("once", 1)]);
}

/// Two values of one shared task held together: the first `await`'s
/// value is read after the second has rewritten the shared frame's value
/// slot, in the scene's code and in a shared caller's body.
const HELD: &str = r#"game Rv255Held { target: dmg, edition: 1 }
var c: u16 = 0
var d: u16 = 0
var e: u8 = 0
task val(by: u8) -> u8 {
  wait 1
  return by * 2 + 1
}
task pick(by: u8) -> u8 {
  let x = await val(by)
  let y = await val(by + 1)
  return x * 7 + y
}
task flag(set: bool) -> bool {
  wait 1
  return set
}
scene S {
  let x = await val(3)
  let y = await val(5)
  c = x as u16 * 100 + y as u16
  let p = await pick(1)
  let q = await pick(2)
  d = p as u16 * 100 + q as u16
  let u = await flag(true)
  let v = await flag(false)
  if u { e += 1 }
  if v { e += 10 }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv255_two_values_of_one_shared_task_are_held_apart() {
    shared_agrees(
        "held",
        HELD,
        &keys(20, ""),
        &[("val", 1), ("pick", 1), ("flag", 1)],
    );
}

/// A `return` out of the shared body's race in the turn it forks, from a
/// site inside a caller's race whose later branch keeps writing.
const SNAP: &str = r#"game Rv255Snap { target: dmg, edition: 1 }
var a: u16 = 0
var f: u16 = 0
task quick(now: bool, k: u8) {
  race {
    if now { return }
    wait 3
  } with {
    loop {
      a = (a * 3 + k as u16) % 9973
      yield
    }
  } finally {
    f = (f * 3 + k as u16) % 9973
  }
}
scene S {
  await quick(true, 1)
  race {
    await quick(true, 2)
    await quick(false, 3)
    await quick(true, 4)
    wait 2
  } with {
    loop {
      a = (a * 3 + 7) % 9973
      yield
    }
  }
  await quick(false, 5)
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv255_a_return_in_the_forking_turn_of_a_shared_race_agrees() {
    shared_agrees("snap", SNAP, &keys(20, ""), &[("quick", 1)]);
}

/// Sites inside the caller's `suspend others` body (an actor's `every`
/// frozen while the shared body waits there), a `match` arm and a loop
/// left by `break` after the await.
const SUSP: &str = r#"game Rv255Susp { target: dmg, edition: 1 }
var a: u16 = 0
var t: u16 = 0
var n: u8 = 0
task step(k: u8) {
  race {
    wait 3
  } with {
    wait 5
  }
  a = (a * 3 + k as u16) % 9973
}
actor M 8x8 {
  every frame { t += 1 }
}
scene S {
  spawn M
  await step(1)
  suspend others {
    await step(2)
    await step(3)
  }
  loop {
    n += 1
    match n {
      1 => { await step(4) }
      2 => { await step(5) }
      _ => { break }
    }
  }
  await step(6)
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv255_shared_sites_in_suspend_match_and_loops_agree() {
    shared_agrees("susp", SUSP, &keys(40, ""), &[("step", 1)]);
}
