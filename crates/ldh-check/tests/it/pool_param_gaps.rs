//! The parts of 03 ▸ Pool parameters still unbuilt in today's checker on
//! 2026-11-13 (leaf y10gH7): `spawn P(…) in into` through a protocol, a
//! pool's `count`, and a kill through a pool parameter attributed at each
//! call to the pool passed, which makes that pool's kind killable for
//! D-REF-ACROSS-WAIT as a `kill` statement does.

use super::core_elab_stmts::probe;

fn parse(src: &str) -> [ldh_syntax::Parse; 1] {
    let p = ldh_syntax::check("t.ldh", src);
    assert!(p.errors().is_empty(), "{:?}\n{src}", p.errors());
    [p]
}

/// Today's checker's diagnostics: `CODE [text at the primary span] message`.
fn today(src: &str) -> Vec<String> {
    let parses = parse(src);
    ldh_check::check(&parses)
        .diagnostics
        .iter()
        .map(|d| {
            let at = src[d.primary.start..d.primary.end].trim();
            format!("{} [{at}] {}", d.code.name(), d.message)
        })
        .collect()
}

const SHOTS: &str = "protocol Projectile { vel: vel2 }
actor Shot: Projectile 8x8 {
  vel: vel2 = (0, 0)
}
actor Rock 8x8 {
  hp: u8 = 1
}
actor Dart 8x8 {
  hp: u8 = 1
}
pool shots: Shot[4]
pool rocks: Rock[2]
pool darts: Dart[2]
";

#[test]
fn a_spawn_through_a_protocol_into_its_pool_parameter_checks() {
    // 03: "`spawn P(…) in into` is the spawn statement with the protocol
    // where a kind goes; it may set P's fields and the root Actor's".
    let src = format!(
        "{SHOTS}proc fire(into: pool Projectile) {{\n  spawn Projectile(pos: (1, 2), vel: (0, 1)) in into else {{ return }}\n  let s = spawn Projectile(vel: (1, 1)) in into else {{ return }}\n  s.vel = (2, 2)\n}}\nproc go() {{\n  fire(shots)\n}}\n"
    );
    assert_eq!(today(&src), Vec::<String>::new());
}

#[test]
fn a_spawn_through_the_root_protocol_into_a_pool_of_actor_checks() {
    // 05-kernel-shmup's `stream(into: pool Actor, …)`: `spawn Actor(pos: p)
    // in into`, setting only the root protocol's fields.
    let src = format!(
        "{SHOTS}task stream(into: pool Actor, from: v2) {{\n  spawn Actor(pos: from) in into else {{ return }}\n  wait 1\n}}\n"
    );
    assert_eq!(today(&src), Vec::<String>::new());
}

#[test]
fn a_spawn_through_a_protocol_is_optional() {
    // "its result is a P? whatever pool is passed".
    let src = format!(
        "{SHOTS}proc fire(into: pool Projectile) {{\n  let s = spawn Projectile() in into\n  s.vel = (2, 2)\n}}\n"
    );
    let d = today(&src);
    assert_eq!(d.len(), 1, "{d:?}");
    assert!(
        d[0].starts_with("D-OPTIONAL-UNCHECKED [s] s may be none here (spawn in into can fail)"),
        "{d:?}"
    );
}

#[test]
fn a_spawn_through_a_protocol_names_only_its_fields() {
    // A field the protocol lacks is refused as a kind's missing field is.
    let kind = today(&format!(
        "{SHOTS}proc fire() {{\n  spawn Rock(nope: 1) in rocks else {{ return }}\n}}\n"
    ));
    let proto = today(&format!(
        "{SHOTS}proc fire(into: pool Projectile) {{\n  spawn Projectile(nope: 1) in into else {{ return }}\n}}\n"
    ));
    assert_eq!(kind.len(), 1, "{kind:?}");
    assert_eq!(proto.len(), 1, "{proto:?}");
    let code = |s: &str| s.split(' ').next().unwrap_or("").to_owned();
    assert_eq!(code(&kind[0]), code(&proto[0]), "{kind:?} {proto:?}");
    assert!(proto[0].contains("Projectile.nope"), "{proto:?}");
}

#[test]
fn a_pools_count_is_a_u8() {
    // 03 ▸ Pool parameters, Revision 130: `into.count` and `rocks.count`
    // read the pool's live members, a u8 (rulings ▸ Seventy-fourth round 1).
    let src = format!(
        "{SHOTS}fn live(into: pool Projectile) -> u8 {{\n  return into.count\n}}\nfn many() -> bool {{\n  let n = rocks.count\n  let m: u8 = live(shots)\n  return n + m > 3\n}}\n"
    );
    assert_eq!(today(&src), Vec::<String>::new());
    // A u8 is no bool: refused where today's checker read Unknown.
    let wrong = today(&format!(
        "{SHOTS}fn bad() -> bool {{\n  return rocks.count\n}}\n"
    ));
    assert_eq!(wrong.len(), 1, "{wrong:?}");
    assert!(wrong[0].starts_with("D-TYPE-MISMATCH"), "{wrong:?}");
}

const CULL: &str = "proc cull(into: pool Actor) {\n  for b in into {\n    kill b\n  }\n}\nproc relay(p: pool Actor) {\n  cull(p)\n}\n";

#[test]
fn a_kill_through_a_pool_of_actor_makes_the_passed_pools_kind_killable() {
    // Thirty-first round 3: "The checker counts it as a kill of the passed
    // pool's kind", at the call that passes it.
    let src = format!(
        "{SHOTS}{CULL}scene Main {{\n  every frame {{\n    cull(rocks)\n  }}\n  let r = spawn Rock() in rocks else {{ return }}\n  wait 1\n  r.hp = 2\n}}\n"
    );
    let d = today(&src);
    assert_eq!(d.len(), 1, "{d:?}");
    assert!(
        d[0].starts_with("D-REF-ACROSS-WAIT [r.hp] r: Rock is held across wait 1 (:27), and Rock can be killed (:24)"),
        "{d:?}"
    );
}

#[test]
fn a_kill_through_a_pool_passed_on_reaches_the_first_caller() {
    // "the pool may be passed on as an argument": relay passes its own
    // pool parameter to cull, so relay's caller's pool is the one killed in.
    let src = format!(
        "{SHOTS}{CULL}scene Main {{\n  every frame {{\n    relay(darts)\n  }}\n  let d = spawn Dart() in darts else {{ return }}\n  wait 1\n  d.hp = 2\n}}\n"
    );
    let d = today(&src);
    assert_eq!(d.len(), 1, "{d:?}");
    assert!(
        d[0].starts_with("D-REF-ACROSS-WAIT [d.hp] d: Dart is held across wait 1"),
        "{d:?}"
    );
}

#[test]
fn a_pool_never_passed_to_a_killing_callee_keeps_its_kind_alive() {
    // Attributed to the pool passed, not to every kind.
    let src = format!(
        "{SHOTS}{CULL}scene Main {{\n  every frame {{\n    cull(rocks)\n  }}\n  let d = spawn Dart() in darts else {{ return }}\n  wait 1\n  d.hp = 2\n}}\n"
    );
    assert_eq!(today(&src), Vec::<String>::new());
}

#[test]
fn a_kill_through_a_pool_of_a_kind_makes_it_killable() {
    let src = format!(
        "{SHOTS}proc cull(into: pool Rock) {{\n  for b in into {{\n    kill b\n  }}\n}}\nscene Main {{\n  every frame {{\n    cull(rocks)\n  }}\n  let r = spawn Rock() in rocks else {{ return }}\n  wait 1\n  r.hp = 2\n}}\n"
    );
    let d = today(&src);
    assert_eq!(d.len(), 1, "{d:?}");
    assert!(d[0].starts_with("D-REF-ACROSS-WAIT [r.hp]"), "{d:?}");
}

#[test]
fn the_elaborator_reads_a_pools_count_as_a_u8() {
    // Already built in the elaborator (03 Revision 130); kept beside
    // today's for the comparison.
    let p = probe(&format!(
        "{SHOTS}fn many() -> bool {{\n  return rocks.count > 3\n}}"
    ));
    assert!(
        p.diags.is_empty() && p.defects.is_empty(),
        "{:?} {:?}",
        p.diags,
        p.defects
    );
}
