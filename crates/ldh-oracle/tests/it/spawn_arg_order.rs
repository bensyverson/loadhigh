//! Review rv178 F1: 04 ▸ 3 ▸ Spawn at the statement sets a new actor's
//! fields by its defaults, then its arguments, so an argument is
//! evaluated after the defaults ran. The interpreter evaluates `n + 5`
//! after `bump()` ran as `c`'s default (ldh-interp lifecycle.rs ▸
//! spawn_in), so `a` is 6; the ROM computed the argument into a temporary
//! before Op::Spawn called the defaults routine, so `a` was 5.

use crate::rv114_probes::{must_agree, ticks};

const ARGS_AFTER_DEFAULTS: &str = r#"game ArgsAfter { target: dmg, edition: 1 }
var n: u8 = 0
var got: u8 = 0
proc bump() -> u8 {
  n += 1
  return n
}
actor K 8x8 {
  a: u8 = 0
  c: u8 = bump()
  loop {
    got = a * 10 + c
    yield
  }
}
pool ks: K[2]
scene S {
  spawn K(a: n + 5) in ks
  loop { yield }
}
start S
"#;

#[test]
fn rv178_an_argument_is_evaluated_after_the_defaults() {
    must_agree("argorder-pooled", ARGS_AFTER_DEFAULTS, &ticks(3));
}

/// The other spawn forms: a single kind given a vector and a scalar that
/// read the proc's `var`; a spawn as a value, its reference read; and a
/// spawn with an `else` into a full pool, whose argument
/// the interpreter does not evaluate.
const FORMS: &str = r#"game ArgsForms { target: dmg, edition: 1 }
var n: u8 = 0
var got: u8 = 0
var via: u8 = 0
var full: u8 = 0
proc bump() -> u8 {
  n += 1
  return n
}
actor B 8x8 {
  a: u8 = 0
  c: u8 = bump()
  loop {
    got = a * 10 + c
    yield
  }
}
actor K 8x8 {
  a: u8 = 0
  c: u8 = bump()
  loop { yield }
}
pool ks: K[2]
scene S {
  spawn B(pos: (n as px, 8), a: n + 1)
  let r = spawn K(a: n * 2) in ks
  if let q = r {
    via = q.a
  }
  spawn K(a: n + 2) in ks
  spawn K(a: n + 3) in ks else {
    full = n
  }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv178_every_spawn_form_evaluates_its_arguments_after_the_defaults() {
    must_agree("argorder-forms", FORMS, &ticks(3));
}
