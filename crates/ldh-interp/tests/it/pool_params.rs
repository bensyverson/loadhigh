//! Spawning through a pool parameter (03 ▸ Pool parameters; leaf ggrXPO):
//! `spawn P(…) in into` reserves its slot in the pool the caller passed,
//! a different pool at each call, `P` the parameter's kind or protocol
//! (`Actor` among them), and a `for` over the parameter walks that pool.

use ldh_ir::TraceRecord;

use crate::support::{input, parse_clean, run};

const HEAD: &str = "game T { target: dmg, edition: 1 }\n";

fn ran(src: &str, ticks: u32) -> Vec<TraceRecord> {
    let src = format!("{HEAD}{src}");
    let files = parse_clean("t.ldh", &src);
    run(&files, &input(ticks, &[])).unwrap_or_else(|e| panic!("{e:?}"))
}

/// Each live actor of kind `kind`: its field `field`'s raw value, in
/// spawn order.
fn fields(r: &TraceRecord, kind: &str, field: &str) -> Vec<i64> {
    r.actors
        .iter()
        .filter(|a| a.kind == kind)
        .map(|a| a.fields[field])
        .collect()
}

const PROJECTILES: &str = "protocol Projectile { vel: vel2 }
actor Shot: Projectile 8x8 {
  vel: vel2 = (0, 0)
}
actor Bolt: Projectile 8x8 {
  hp: u8 = 3
  vel: vel2 = (0, 0)
}
pool shots: Shot[2]
pool bolts: Bolt[4]
var fails: u8 = 0
proc fire(into: pool Projectile, v: vel2) {
  spawn Projectile(pos: (1, 2), vel: v) in into else {
    fails += 1
    return
  }
}
";

#[test]
fn a_protocol_spawn_fills_the_pool_each_call_passes() {
    // Two calls into `shots`, two into `bolts`, and a third into the full
    // `shots`, whose spawn fails into its `else`. `vel` is the protocol's
    // first field and Bolt's second: each set where its kind declares it,
    // and Bolt's own `hp` keeps its default.
    let r = ran(
        &format!(
            "{PROJECTILES}scene S {{\n  fire(shots, (1, 0))\n  fire(bolts, (0, 1))\n  fire(bolts, (0, 2))\n  fire(shots, (2, 0))\n  fire(shots, (3, 0))\n  loop {{ yield }}\n}}\nstart S\n"
        ),
        2,
    );
    assert_eq!(r[1].pools["shots"], 2);
    assert_eq!(r[1].pools["bolts"], 2);
    assert_eq!(r[1].vars["fails"], 1);
    assert_eq!(fields(&r[1], "Shot", "vel.x"), [256, 512]);
    assert_eq!(fields(&r[1], "Bolt", "vel.y"), [256, 512]);
    assert_eq!(fields(&r[1], "Bolt", "hp"), [3, 3]);
    assert_eq!(fields(&r[1], "Bolt", "pos.x"), [256, 256]);
}

#[test]
fn a_for_over_a_protocol_pool_parameter_walks_the_pool_passed() {
    // std.shmup's `advance(into: pool Projectile)`: each member moved by
    // its own `vel`, read and written through the protocol.
    let r = ran(
        &format!(
            "{PROJECTILES}proc advance(into: pool Projectile) {{\n  for b in into {{\n    b.pos += b.vel\n  }}\n}}\nscene S {{\n  fire(shots, (1, 0))\n  fire(bolts, (0, 2))\n  wait 1\n  advance(shots)\n  advance(bolts)\n  advance(bolts)\n  loop {{ yield }}\n}}\nstart S\n"
        ),
        3,
    );
    assert_eq!(fields(&r[2], "Shot", "pos.x"), [2 * 256]);
    assert_eq!(fields(&r[2], "Shot", "pos.y"), [2 * 256]);
    assert_eq!(fields(&r[2], "Bolt", "pos.x"), [256]);
    assert_eq!(fields(&r[2], "Bolt", "pos.y"), [6 * 256]);
}

const ROCKS: &str = "actor Rock 8x8 {
  hp: u8 = 1
}
pool near: Rock[3]
pool far: Rock[3]
var ok: u8 = 0
var in_near: u8 = 0
var in_far: u8 = 0
proc add(into: pool Rock, h: u8) -> bool {
  if let r = spawn Rock(hp: h) in into {
    r.hp += 1
    return true
  }
  return false
}
fn total(of: pool Rock) -> u8 {
  var n: u8 = 0
  for r in of {
    n += r.hp
  }
  return n
}
";

#[test]
fn a_kind_spawn_through_a_parameter_reaches_each_of_two_pools_of_the_kind() {
    // The reference the spawn gives is the passed pool's member, and a
    // `for` over the parameter walks the pool passed.
    let r = ran(
        &format!(
            "{ROCKS}scene S {{\n  let a = add(near, 4)\n  let b = add(far, 7)\n  let c = add(far, 9)\n  if a && b && c {{ ok = 1 }}\n  wait 1\n  in_near = total(near)\n  in_far = total(far)\n  loop {{ yield }}\n}}\nstart S\n"
        ),
        3,
    );
    assert_eq!(r[2].pools["near"], 1);
    assert_eq!(r[2].pools["far"], 2);
    assert_eq!(r[2].vars["ok"], 1);
    assert_eq!(r[2].vars["in_near"], 5);
    assert_eq!(r[2].vars["in_far"], 8 + 10);
}

#[test]
fn a_spawn_through_a_parameter_into_a_full_pool_is_none() {
    // 04 §3: a pool full at the statement fails the spawn; through a
    // parameter the result is a `P?` (03 ▸ Pool parameters).
    let r = ran(
        &format!(
            "{ROCKS}scene S {{\n  repeat 4 {{\n    let a = add(near, 1)\n    if a {{ ok += 1 }}\n  }}\n  loop {{ yield }}\n}}\nstart S\n"
        ),
        2,
    );
    assert_eq!(r[1].pools["near"], 3);
    assert_eq!(r[1].pools["far"], 0);
    assert_eq!(r[1].vars["ok"], 3);
}

#[test]
fn a_spawn_of_actor_through_a_parameter_fills_pools_of_two_kinds() {
    // 05-kernel-shmup's `stream(into: pool Actor, …)` spawns `Actor(pos:
    // p)`; this interpreter does not run an awaited task yet, so a proc
    // does it here, into a pool of one kind and then of another.
    let r = ran(
        &format!(
            "{PROJECTILES}actor Rock 8x8 {{\n  hp: u8 = 1\n}}\npool rocks: Rock[4]\nproc drop(into: pool Actor, from: v2, count: u8) {{\n  var p = from\n  repeat count {{\n    spawn Actor(pos: p) in into\n    p += (8, 0)\n  }}\n}}\nscene S {{\n  drop(shots, (0, 0), 2)\n  drop(rocks, (0, 8), 3)\n  loop {{ yield }}\n}}\nstart S\n"
        ),
        2,
    );
    assert_eq!(r[1].pools["shots"], 2);
    assert_eq!(r[1].pools["rocks"], 3);
    assert_eq!(fields(&r[1], "Shot", "pos.x"), [0, 8 * 256]);
    assert_eq!(fields(&r[1], "Rock", "pos.x"), [0, 8 * 256, 16 * 256]);
    assert_eq!(fields(&r[1], "Rock", "pos.y"), [8 * 256; 3]);
    assert_eq!(fields(&r[1], "Rock", "hp"), [1; 3]);
}

#[test]
#[ignore = "red: ldh-interp reads no `camera` yet, which std.shmup's offscreen reads"]
fn std_shmups_advance_moves_and_culls_the_pool_passed() {
    // std.shmup, embedded (leaf 1Kvtb8): `advance` moves each member of
    // the caller's pool by its `vel` and kills one wholly off the screen
    // (05-kernel-shmup ▸ The kernel). Its patterns (`aimed`, `fan`) call
    // `aim` and `rotated`, built-ins this interpreter does not run yet, so
    // the scene spawns the shots itself.
    let r = ran(
        "use std.shmup { Projectile }\nactor Shot: Projectile 8x8 {\n  vel: vel2 = (0, 0)\n}\npool shots: Shot[4]\nscene S {\n  spawn Shot(pos: (10, 20), vel: (2, 0)) in shots\n  spawn Shot(pos: (150, 20), vel: (8, 0)) in shots\n  every frame { shmup.advance(shots) }\n  loop { yield }\n}\nstart S\n",
        4,
    );
    assert_eq!(r[0].pools["shots"], 2);
    assert_eq!(fields(&r[0], "Shot", "vel.x"), [2 * 256, 8 * 256]);
    // The second shot passes x = 160 (SCREEN_W) on its second move and is
    // culled; the first moves 2 px a tick.
    assert_eq!(r[3].pools["shots"], 1);
    let first = fields(&r[3], "Shot", "pos.x")[0];
    assert!(first > 10 * 256, "not moved: {first}");
    assert_eq!(fields(&r[2], "Shot", "pos.x")[0] + 2 * 256, first);
}

#[test]
fn a_spawn_into_a_pool_of_another_kind_is_not_run() {
    // Leaf zZ1Nse (ldh-fuzz, seed 1 case 1033): the interpreter stopped
    // with Unsupported 'a pool of that kind'. The elaborator refuses it
    // (12 Revision 42), so the program has no typed AST to run.
    let src = format!(
        "{HEAD}actor Mortal 8x8 {{\n  id: u8 = 0\n  every frame {{}}\n}}\npool ms: Caller[3]\nactor Caller 8x8 {{}}\nscene K {{\n  spawn Mortal(id: 4) in ms\n}}\nstart K\n"
    );
    let diags = crate::support::no_typed_ast(&[ldh_syntax::check("t.ldh", &src)]);
    assert!(
        diags.iter().any(|d| d.starts_with(
            "D-TYPE-MISMATCH [Mortal] expected Caller in a spawn into ms, a pool Caller, found Mortal"
        )),
        "{diags:?}"
    );
}
