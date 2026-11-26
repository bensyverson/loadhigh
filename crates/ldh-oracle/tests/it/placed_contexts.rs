//! Procs placed in their caller (question 908 (a), ae7cd7aa) in record
//! defaults, walks, handlers and chains. Each asserts what the language
//! requires: build and agree, or a refusal by name.

use crate::rv114_probes::{agrees_or_is_refused, must_agree, ticks};

const COPY_BOUND: &str = "copying more than 4096 statements";

const PRESS: &str = r#"{"ticks": 8, "keys": [[1, ["a"]], [2, []]], "pokes": []}"#;

/// A record field's default calls a placed proc (an `emit`), and a K1
/// routine (a proc with a parameter and a value, nothing placed in its own
/// body) constructs the record leaving that field out.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_placed_proc_in_a_default_inside_a_routine() {
    agrees_or_is_refused(
        "pctx-default-in-routine",
        r#"game T { target: dmg, edition: 1 }
var pings: u8 = 0
var got: u8 = 0
proc mk() -> u8 {
  emit ping
  return 3
}
record R { a: u8 = mk(), b: u8 = 1 }
proc k1(x: u8) -> u8 {
  let r = R(b: x)
  return r.a + r.b
}
scene S {
  on ping { pings += 1 }
  got = k1(4)
  loop { yield }
}
start S
"#,
        &ticks(4),
        "the backend does not lower",
    );
}

/// The same default constructed in the scene's own code.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_placed_proc_in_a_default_at_trail_level() {
    agrees_or_is_refused(
        "pctx-default-trail",
        r#"game T { target: dmg, edition: 1 }
var pings: u8 = 0
var got: u8 = 0
proc mk() -> u8 {
  emit ping
  return 3
}
record R { a: u8 = mk(), b: u8 = 1 }
scene S {
  on ping { pings += 1 }
  let r = R(b: 4)
  got = r.a + r.b
  loop { yield }
}
start S
"#,
        &ticks(4),
        "the backend does not lower",
    );
}

/// A placed proc with its own pool walk, returning from inside it, called
/// from inside a walk of another pool: the inner walk must be left.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_placed_return_from_inner_walk_inside_outer_walk() {
    agrees_or_is_refused(
        "pctx-inner-walk-return",
        r#"game T { target: dmg, edition: 1 }
var hits: u8 = 0
var tot: u8 = 0
actor F 8x8 {
  w: u8 = 1
  loop { yield }
}
pool fs: F[2]
actor Z 8x8 {
  w: u8 = 2
  loop { yield }
}
pool zs: Z[3]
proc look(k: u8) {
  for z in zs {
    if z.w > k {
      emit ping
      return
    }
  }
  tot += 10
}
scene S {
  on ping { hits += 1 }
  spawn F in fs
  spawn F in fs
  spawn Z in zs
  spawn Z in zs
  yield
  for f in fs {
    look(f.w)
    tot += 1
  }
  loop { yield }
}
start S
"#,
        &ticks(5),
        "the backend does not lower",
    );
}

/// A placed proc that kills the walked item and spawns into the walked
/// pool mid-walk.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_placed_kill_and_spawn_in_walked_pool() {
    agrees_or_is_refused(
        "pctx-walk-kill-spawn",
        r#"game T { target: dmg, edition: 1 }
var seen: u8 = 0
var live: u8 = 0
actor Z 8x8 {
  w: u8 = 2
  loop { yield }
}
pool zs: Z[4]
proc churn(z: Z) {
  kill z
  spawn Z(w: 7) in zs
}
scene S {
  spawn Z in zs
  spawn Z in zs
  yield
  for z in zs {
    seen += z.w
    churn(z)
  }
  live = zs.count
  loop { yield }
}
start S
"#,
        &ticks(5),
        "the backend does not lower",
    );
}

/// Two calls of one placed proc whose value is a vector, one feeding the
/// other's argument while a later argument is stored first.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_placed_value_feeds_a_later_argument() {
    must_agree(
        "pctx-value-arg",
        r#"game T { target: dmg, edition: 1 }
var pings: u8 = 0
var got: u8 = 0
proc step(a: u8, b: u8) -> u8 {
  let t = a + b
  if t > 5 {
    emit ping
  }
  return t
}
scene S {
  on ping { pings += 1 }
  let x = step(1, 2)
  got = step(9, x)
  loop { yield }
}
start S
"#,
        &ticks(4),
    );
}

/// A handler entered by a placed proc's `emit` calls another placed proc
/// whose argument is the first one's parameter-dependent global.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_placed_handler_calls_placed_proc() {
    must_agree(
        "pctx-handler-placed",
        r#"game T { target: dmg, edition: 1 }
var a1: u8 = 0
var b1: u8 = 0
var c1: u8 = 0
actor Z 8x8 {
  loop { yield }
}
pool zs: Z[3]
proc second(n: u8) -> u8 {
  spawn Z in zs
  return n + 1
}
proc first(m: u8) -> u8 {
  a1 = m
  emit ping
  b1 = m
  return m * 2
}
scene S {
  on ping { c1 = second(a1) }
  let r = first(5)
  a1 = first(r)
  loop { yield }
}
start S
"#,
        &ticks(4),
    );
}

/// `n` placed procs, each calling the one before it twice, the first an
/// `emit`; a key press calls the last: 2^n copies of the `emit`.
fn doubling_chain(n: u32) -> String {
    let mut src = String::from(
        "game T { target: dmg, edition: 1 }\nvar pings: u8 = 0\nproc p0() {\n  emit ping\n}\n",
    );
    for i in 1..=n {
        src.push_str(&format!(
            "proc p{i}() {{\n  p{}()\n  p{}()\n}}\n",
            i - 1,
            i - 1
        ));
    }
    src.push_str(&format!(
        "scene S {{\n  on ping {{ pings += 1 }}\n  on press a {{ p{n}() }}\n  loop {{ yield }}\n}}\nstart S\n"
    ));
    src
}

/// A chain whose copies would overflow a ROM bank (14 levels: a section of
/// 0x1DFFE bytes) is refused by name, not left to fail in the assembler.
#[test]
fn placed_doubling_chain() {
    agrees_or_is_refused("pctx-doubling", &doubling_chain(14), PRESS, COPY_BOUND);
}

/// A chain that fits (128 copies) builds and agrees: the bound refuses
/// nothing that builds.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_placed_doubling_chain_within_the_bound() {
    must_agree("pctx-doubling-fits", &doubling_chain(7), PRESS);
}
