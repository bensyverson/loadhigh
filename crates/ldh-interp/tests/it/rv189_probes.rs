//! Review rv189's probes of 5bb84faa: programs the checker accepts, run.

use crate::support::{check, input, not_run, parse_clean, run};

/// A record default constructed in a spawn's argument calls a proc that
/// emits; the scene's handler for the event goes to a scene. The checker
/// accepts it; the run must not stop.
#[test]
fn an_emit_from_a_spawns_argument_whose_handler_goes_to_a_scene_runs() {
    let src = "game T { target: dmg, edition: 1 }\nevent Ping\nvar n: u8 = 0\nproc ping() -> u8 {\n  emit Ping\n  return 1\n}\nrecord Q { b: u8 = ping() }\nactor K 8x8 {\n  q: Q = Q(b: 1)\n  loop { yield }\n}\nscene S {\n  on Ping {\n    goto B\n  }\n  wait 1\n  spawn K(q: Q())\n  loop { yield }\n}\nscene B {\n  loop {\n    n += 1\n    yield\n  }\n}\nstart S\n";
    let files = parse_clean("t.ldh", src);
    let got = run(&files, &input(4, &[]));
    assert!(got.is_ok(), "{got:?}");
}

/// A kind's default spawns another of its own kind through a protocol
/// pool parameter: D-DEFAULT-SPAWNS-OWN-KIND now, as the kind-named twin
/// is, since a protocol spawn runs every conformer's defaults (review rv189
/// F1). Forced past the checker, the interpreter runs it as it did when
/// the checker accepted it. The backend lowers no protocol spawn yet.
#[test]
fn a_protocol_spawn_of_the_defaults_own_kind_is_not_run() {
    let src = "game T { target: dmg, edition: 1 }\nprotocol Has { k: u8 }\nactor K: Has 8x8 {\n  k: u8 = mk(ks)\n  loop { yield }\n}\npool ks: K[3]\nvar made: u8 = 0\nvar count: u8 = 0\nproc mk(p: pool Has) -> u8 {\n  made += 1\n  spawn Has(k: 1) in p\n  return made\n}\nscene S {\n  wait 1\n  spawn K() in ks\n  wait 1\n  for k in ks {\n    count += k.k\n  }\n  loop { yield }\n}\nstart S\n";
    let files = parse_clean("t.ldh", src);
    not_run(&files, "D-DEFAULT-SPAWNS-OWN-KIND");
    let mut checked = check(&files);
    checked.typed.verdict = ldh_ir::ast::Verdict::Accepted;
    let got = ldh_interp::trace(&checked, &input(5, &[]));
    assert!(got.is_ok(), "{got:?}");
}

/// `E` spawns `K(q: Q())`; `Q`'s left-out default calls `zap`, which
/// kills `victim`, the spawner. In a field default a kill of the spawner
/// is seen at the end of the spawner's statement (question 366); in a
/// spawn's argument the code runs as the spawner, so the kill stops "its"
/// trail inside the spawn.
const KILLS_SPAWNER: &str = "game T { target: dmg, edition: 1 }\nvar victim: E? = none\nvar n: u8 = 0\nproc zap() -> u8 {\n  if let v = victim {\n    kill v\n  }\n  return 1\n}\nrecord Q { b: u8 = zap() }\nactor K 8x8 {\n  q: Q = Q(b: 1)\n  loop { yield }\n}\nactor E 8x8 {\n  wait 1\n  STMT\n  loop {\n    n += 1\n    yield\n  }\n}\nscene S {\n  victim = spawn E()\n  loop { yield }\n}\nstart S\n";

#[test]
#[ignore = "red probe: review rv189 F3"]
fn a_spawns_argument_whose_default_kills_the_spawner_runs() {
    let src = KILLS_SPAWNER.replace("STMT", "spawn K(q: Q())");
    let files = parse_clean("t.ldh", &src);
    let got = run(&files, &input(5, &[]));
    assert!(got.is_ok(), "{got:?}");
}

/// The same construction on the spawner's trail, let on the line before.
#[test]
fn the_same_construction_on_the_trail_runs() {
    let src = KILLS_SPAWNER.replace("STMT", "let q = Q()\n  spawn K(q: q)");
    let files = parse_clean("t.ldh", &src);
    let got = run(&files, &input(5, &[]));
    assert!(got.is_ok(), "{got:?}");
}

/// A `when` trigger's condition constructs a record whose left-out
/// default goes to a scene: the runtime evaluates the condition before
/// any trail of the handler runs, so the checker refuses it
/// (D-DEFAULT-NEEDS-TRAIL, review rv189 F4). Forced past the checker, the
/// interpreter's guard still stops the run as Unsupported (scheduler.rs ▸
/// edge).
#[test]
fn a_when_condition_whose_default_goes_to_a_scene_is_not_run() {
    let src = "game T { target: dmg, edition: 1 }\nvar go: bool = false\nvar n: u8 = 0\nproc leave() -> u8 {\n  if go {\n    goto B\n  }\n  return 1\n}\nrecord Q { b: u8 = leave() }\nscene S {\n  when Q().b >= 1 {\n    n += 1\n  }\n  wait 1\n  go = true\n  loop { yield }\n}\nscene B {\n  loop {\n    n += 1\n    yield\n  }\n}\nstart S\n";
    let files = parse_clean("t.ldh", src);
    not_run(&files, "D-DEFAULT-NEEDS-TRAIL");
    let mut checked = check(&files);
    checked.typed.verdict = ldh_ir::ast::Verdict::Accepted;
    match ldh_interp::trace(&checked, &input(5, &[])) {
        Err(ldh_interp::RunError::Unsupported(u)) => {
            assert!(u.what.contains("stops its trail"), "{u:?}");
        }
        other => panic!("expected the guard's stop, got {other:?}"),
    }
}

/// The same emit from an actor's field default.
#[test]
fn an_emit_from_a_field_default_whose_handler_goes_to_a_scene_runs() {
    let src = "game T { target: dmg, edition: 1 }\nevent Ping\nvar n: u8 = 0\nproc ping() -> u8 {\n  emit Ping\n  return 1\n}\nactor K 8x8 {\n  x: u8 = ping()\n  loop { yield }\n}\nscene S {\n  on Ping {\n    goto B\n  }\n  wait 1\n  spawn K()\n  loop { yield }\n}\nscene B {\n  loop {\n    n += 1\n    yield\n  }\n}\nstart S\n";
    let files = parse_clean("t.ldh", src);
    let got = run(&files, &input(4, &[]));
    assert!(got.is_ok(), "{got:?}");
}
