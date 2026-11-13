//! A spawn into a pool parameter in the elaborator (03 ▸ Pool parameters;
//! 04 §3 ▸ Recycling pools; leaf ggrXPO): `spawn P(…) in into`, `P` the
//! parameter's kind or protocol (`Actor` among them), gets a typed AST
//! whose target is the parameter, a `P?` whatever pool is passed, and
//! std.shmup's bodies (05-kernel-shmup ▸ The kernel) elaborate whole.

use super::core_elab_stmts::{probe, refused, typed};

#[track_caller]
fn has(t: &str, want: &str) {
    assert!(t.contains(want), "wanted {want} in:\n{t}");
}

const SHOTS: &str = "protocol Projectile { vel: vel2 }
actor Shot: Projectile 8x8 {
  vel: vel2 = (0, 0)
}
actor Rock 8x8 {
  hp: u8 = 1
}
pool shots: Shot[4]
pool sparks: Shot[4] recycle
pool rocks: Rock[2]
";

#[test]
fn a_spawn_through_a_protocol_into_its_pool_parameter_is_typed() {
    // 03: "`spawn P(…) in into` is the spawn statement with the protocol
    // where a kind goes; it may set P's fields and the root Actor's".
    let t = typed(&format!(
        "{SHOTS}proc fire(into: pool Projectile) {{\n  spawn Projectile(pos: (1, 2), vel: (0, 1)) in into else {{ return }}\n}}\nproc go() {{\n  fire(shots)\n}}"
    ));
    has(
        &t,
        "spawn Projectile(pos: v2(1.0px, 2.0px), vel: vel2(0.0fx, 1.0fx)) in into else {",
    );
}

#[test]
fn a_spawn_of_the_parameters_kind_into_it_is_typed() {
    let t = typed(&format!(
        "{SHOTS}proc add(into: pool Rock) {{\n  spawn Rock(hp: 2) in into\n}}\nproc go() {{\n  add(rocks)\n}}"
    ));
    has(&t, "spawn Rock(hp: 2u8) in into");
}

#[test]
fn a_spawn_through_the_root_protocol_into_a_pool_of_actor_is_typed() {
    // 05-kernel-shmup's `stream(into: pool Actor, …)`.
    let t = typed(&format!(
        "{SHOTS}task stream(into: pool Actor, from: v2) {{\n  spawn Actor(pos: from) in into\n  wait 1\n}}"
    ));
    has(&t, "spawn Actor(pos: from) in into");
}

#[test]
fn a_spawn_through_a_pool_parameter_is_optional_even_of_a_recycling_pool() {
    // 04 §3: "A spawn through a pool parameter is still a `P?`, since the
    // callee cannot know which pool it was passed"; the `else` decides
    // the `let` (04 §3, spawn at the statement).
    let t = typed(&format!(
        "{SHOTS}proc fire(into: pool Shot) -> bool {{\n  if let s = spawn Shot() in into {{\n    s.vel = (1, 1)\n    return true\n  }}\n  return false\n}}\nproc go() {{\n  let a = fire(sparks)\n}}"
    ));
    has(&t, "spawn Shot in into");
    let t = typed(&format!(
        "{SHOTS}proc fire(into: pool Projectile) {{\n  let s = spawn Projectile() in into else {{ return }}\n  s.vel = (2, 2)\n}}"
    ));
    has(&t, "spawn Projectile in into");
}

#[test]
fn an_unchecked_spawn_through_a_pool_parameter_is_refused() {
    // The `P?` is read where it may be none: the elaborator's judge.
    let p = probe(&format!(
        "{SHOTS}proc fire(into: pool Projectile) {{\n  let s = spawn Projectile() in into\n  s.vel = (2, 2)\n}}"
    ));
    assert!(p.defects.is_empty(), "{:?}", p.defects);
    assert!(p.program.is_none());
    assert!(
        p.diags
            .iter()
            .any(|d| d.starts_with("D-OPTIONAL-UNCHECKED [s]")),
        "{:?}",
        p.diags
    );
}

#[test]
fn a_spawn_through_a_protocol_into_a_declared_pool_is_still_refused() {
    // Only a pool parameter takes `P(…)`; a declared pool spawns its kind.
    let p = probe(&format!(
        "{SHOTS}proc fire() {{\n  spawn Projectile() in shots else {{ return }}\n}}"
    ));
    assert!(p.program.is_none(), "{:?}", p.program);
    assert!(p.defects.is_empty(), "{:?}", p.defects);
    assert_eq!(
        p.earlier,
        ["D-UNKNOWN-NAME Projectile is not declared; nearest: Projectile"]
    );
}

#[test]
fn a_protocol_spawned_into_a_pool_parameter_of_a_kind_is_a_mismatch() {
    // Revision 111's rule for a kind, for a protocol: `pool Shot` spawns
    // only `Shot(…)`. Today's checker says D-UNKNOWN-NAME there.
    let d = refused(&format!(
        "{SHOTS}proc fire(into: pool Shot) {{\n  spawn Projectile() in into\n}}"
    ));
    assert!(
        d.starts_with(
            "D-TYPE-MISMATCH [Projectile] expected Shot in a spawn into into, a pool Shot"
        ),
        "{d}"
    );
}

#[test]
fn a_protocol_spawned_into_a_parameter_that_is_no_pool_is_unknown() {
    // As today's checker words it (expr.rs ▸ spawns_protocol): only a pool
    // parameter takes a protocol where a kind goes.
    let p = probe(&format!(
        "{SHOTS}proc fire(n: u8) {{\n  spawn Projectile() in n\n}}"
    ));
    assert!(p.program.is_none());
    assert!(p.defects.is_empty(), "{:?}", p.defects);
    assert_eq!(
        p.earlier,
        ["D-UNKNOWN-NAME Projectile is not declared; nearest: Projectile"]
    );
}

#[test]
fn a_spawn_through_a_protocol_names_its_fields_by_the_protocol() {
    // `vel` is the protocol's field 0 and `pos` a root field after it, in
    // the protocol's order (part 12 ▸ The typed AST 7), whatever order a
    // conforming kind declares them in.
    let src = "protocol P { vel: vel2 }\nactor A: P 8x8 {\n  hp: u8 = 1\n  vel: vel2 = (0, 0)\n}\npool as_: A[2]\nproc fire(into: pool P) {\n  spawn P(vel: (1, 0), pos: (3, 4)) in into\n}\nproc go() {\n  fire(as_)\n}";
    let t = typed(src);
    has(
        &t,
        "spawn P(vel: vel2(1.0fx, 0.0fx), pos: v2(3.0px, 4.0px)) in into",
    );
}

/// The blocks of 05-kernel-shmup.md ▸ The kernel: std.shmup's bodies.
fn shmup_kernel() -> String {
    let part = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../project/design/05-kernel-shmup.md"
    ))
    .expect("the shmup kernel's design part");
    let kernel = part
        .split_once("## The kernel")
        .map(|(_, rest)| rest)
        .expect("a section named The kernel");
    let mut out = String::new();
    for block in kernel.split("```ldh\n").skip(1) {
        let (body, _) = block.split_once("```").expect("a closed block");
        out.push_str(body);
    }
    out
}

#[test]
fn std_shmups_bodies_give_a_typed_ast() {
    // Leaf y10gH7: "the elaborator's only defects there are the spawns into
    // pool parameters"; now none.
    let src = shmup_kernel();
    let parses = [ldh_syntax::check("shmup.ldh", &src)];
    assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
    let p = ldh_check::core_lang::debug::elaborated(&parses);
    assert!(p.old_clean, "today's checker refuses it: {:?}", p.earlier);
    assert!(p.defects.is_empty(), "defects: {:?}", p.defects);
    assert!(p.diags.is_empty(), "diags: {:?}", p.diags);
    let t = p.program.expect("a typed AST");
    for want in [
        "spawn Projectile(pos: from, vel: aim(from, at, speed, 256u16)) in into",
        "spawn Actor(pos: p) in into",
    ] {
        has(&t, want);
    }
    let typed = ldh_check::check(&parses).typed;
    assert!(typed.is_some(), "Checked.typed is None");
}
