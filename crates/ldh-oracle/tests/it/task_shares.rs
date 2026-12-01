//! Leaf Ns9g9S, task sharing (project/2026-11-22-task-sharing.md): with
//! the threshold forced to 0, every task awaited at two sites or more on
//! one trail is lowered once there and each `await` jumps in, its return
//! index in the frame. Each program is built through gbcli and compared
//! with the interpreter tick by tick, and asserts that its tasks were
//! shared, so a fall back to copying cannot pass for agreement.

use ldh_ir::Input;
use ldh_oracle::compare;
use ldh_oracle::gbcli::{Plan, Serve, Symbols, run_rom};

use crate::built_roms::build;
use crate::support::{Case, gbcli, interpret, workdir};

fn keys(ticks: u32, keys: &str) -> String {
    format!(r#"{{"ticks": {ticks}, "keys": [{keys}], "pokes": []}}"#)
}

/// Lowers `source` with every pair shared, checks each `(task, frames)`
/// in `shared` has that many frames, and compares the ROM with the
/// interpreter over `input`.
pub(crate) fn shared_agrees(name: &str, source: &str, input: &str, shared: &[(&str, usize)]) {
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
    let work = workdir("shares", name);
    let Some(rom) = build(&bin, &work, name, &asm) else {
        eprintln!("skipped {name}: no RGBDS");
        return;
    };
    let sym = std::fs::read_to_string(rom.with_extension("sym")).expect("the ROM's .sym");
    let plan = Plan::new(&layout, &Symbols::parse(&sym)).expect("the lowered layout");
    let input = Input::from_json(input).unwrap();
    let mut serve =
        Serve::start(&bin, &work, Some((&format!("shares-{name}"), &rom))).expect("gbcli serve");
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

/// Three awaits of one task across ticks, two taking its value, and code
/// after each that only the continuation runs.
const VALUES: &str = r#"game ShareValues { target: dmg, edition: 1 }
var a: u8 = 0
var b: u8 = 0
var c: u8 = 0
task step(by: u8) -> u8 {
  wait 2
  a += by
  return a
}
scene S {
  let x = await step(1)
  b = x
  let y = await step(2)
  b += y
  await step(3)
  c = 7
  loop { yield }
}
start S
"#;

#[test]
fn a_shared_task_awaited_across_ticks_returns_to_each_site() {
    shared_agrees("values", VALUES, &keys(14, ""), &[("step", 1)]);
}

/// A shared task's race with a `finally`, won by each branch, and an
/// outer race around a later site won while the body waits (the body's
/// record nulled, its `finally` run, then the outer one's), then the task
/// awaited again; the first site is outside any race, so the outer race
/// names the body's record walked elsewhere.
const RACES: &str = r#"game ShareRaces { target: dmg, edition: 1 }
var a: u8 = 0
var f: u16 = 0
var g: u8 = 0
task hold(by: u8) {
  race {
    wait 4
    a += by
  } with {
    wait 6
    a += 100
  } finally {
    f = f * 3 + by as u16
  }
}
task late(by: u8) {
  race {
    wait 7
  } with {
    wait 3
    a += by
  }
}
scene S {
  await hold(1)
  race {
    await hold(2)
  } with {
    wait 2
    g += 1
  } finally {
    f = f * 3 + 9
  }
  wait 10
  await hold(3)
  await late(10)
  race {
    await late(20)
  } with {
    wait 1
  }
  wait 10
  await late(30)
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_race_around_a_shared_task_aborts_it_and_runs_its_finally() {
    shared_agrees("races", RACES, &keys(70, ""), &[("hold", 1), ("late", 1)]);
}

/// `return` out of a shared task's race, from its first branch and from
/// a later one (a rejoin into the shared body), at two sites each.
const RETURNS: &str = r#"game ShareReturns { target: dmg, edition: 1 }
var a: u8 = 0
var f: u8 = 0
task early(first: bool) {
  race {
    wait 2
    if first { return }
    wait 3
  } with {
    wait 4
    if !first { return }
    wait 5
  } finally {
    f += 1
  }
  a += 50
}
scene S {
  await early(true)
  a += 1
  await early(false)
  a += 2
  await early(true)
  a += 4
  await early(false)
  a += 8
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_return_out_of_a_shared_tasks_race_goes_back_to_its_site() {
    shared_agrees("returns", RETURNS, &keys(30, ""), &[("early", 1)]);
}

/// Shared in shared, and shared awaited directly beside it; a copied task
/// (awaited once) awaiting a shared one.
const NESTED: &str = r#"game ShareNested { target: dmg, edition: 1 }
var a: u16 = 0
task inner(by: u8) {
  race {
    wait 2
  } with {
    wait 3
  }
  a = a * 3 + by as u16
}
task outer(by: u8) {
  await inner(by)
  await inner(by + 1)
}
task once() {
  await inner(9)
  await outer(7)
}
scene S {
  await outer(1)
  await inner(5)
  await outer(3)
  await once()
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_nested_shared_tasks_agree() {
    shared_agrees(
        "nested",
        NESTED,
        &keys(40, ""),
        &[("inner", 1), ("outer", 1), ("once", 1)],
    );
}

/// A `when` handler's trail and a `press` handler's, each awaiting a
/// shared task of its own twice, at once with the scene's own; a scene
/// change from a handler while the scene's shared body waits in its race
/// (phase 5's abort runs its `finally`).
const HANDLERS: &str = r#"game ShareHandlers { target: dmg, edition: 1 }
var a: u8 = 0
var w: u8 = 0
var f: u8 = 0
var t: u8 = 0
task bump(by: u8) {
  wait 2
  a += by
}
task tick2(by: u8) {
  race {
    wait 3
    w += by
  } with {
    wait 8
  } finally {
    f += 1
  }
}
scene S {
  every frame { t += 1 }
  when t > 4 {
    await bump(1)
    await bump(2)
  }
  on press a {
    await bump(10)
    await bump(20)
  }
  on press b { goto T }
  await tick2(1)
  await tick2(2)
  await tick2(3)
  loop { yield }
}
scene T {
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_handlers_trails_share_their_own_and_a_scene_change_aborts_a_shared_body() {
    shared_agrees(
        "handlers",
        HANDLERS,
        &keys(24, r#"[3, ["a"]], [4, []], [8, ["b"]], [9, []]"#),
        &[("bump", 2), ("tick2", 1)],
    );
}

/// An actor's script (one slot) awaiting a shared task twice, the body
/// reading its parameter; a kill of the actor from a handler while the
/// body waits runs its `finally` in phase 5.
const ACTOR: &str = r#"game ShareActor { target: dmg, edition: 1 }
var a: u8 = 0
var f: u8 = 0
task drift(by: u8) {
  race {
    wait 3
    a += by
  } with {
    wait 9
  } finally {
    f += by
  }
}
actor M 8x8 {
  on press a { kill }
  await drift(1)
  await drift(2)
  await drift(4)
  loop { yield }
}
scene S {
  spawn M
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_an_actors_shared_task_agrees_and_a_kill_aborts_it() {
    shared_agrees(
        "actor",
        ACTOR,
        &keys(16, r#"[5, ["a"]], [6, []]"#),
        &[("drift", 1)],
    );
}

/// Sites in a `repeat`, a range `for` and an array walk whose body waits
/// (the RPG's FIRE branch), the loop counters the caller's.
const LOOPS: &str = r#"game ShareLoops { target: dmg, edition: 1 }
var a: u16 = 0
var xs: u8[3] = [2, 3, 4]
task add(by: u8) {
  wait 1
  a = a * 2 + by as u16
}
scene S {
  repeat 2 { await add(1) }
  for i in 0..3 { await add(i) }
  for (i, x) in xs { await add(x + i) }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_shared_sites_in_loops_agree() {
    shared_agrees("loops", LOOPS, &keys(20, ""), &[("add", 1)]);
}
