//! Callables a program reaches by a route the live-callable scan
//! (live_callables.rs; leaf tGcOM4) must not miss: a `when` guard or
//! trigger, a field, parameter or record default, a raster band, a
//! `finally`, a task awaited by a task, a global initializer. Each program
//! must lower; a refusal "a call of a callable the live-callable scan
//! missed" is the failure (review rv272).

use crate::support::lower_text;

fn lowers(name: &str, body: &str) {
    let src = format!("game G {{ target: dmg, edition: 1 }}\n{body}\n");
    if let Err(e) = lower_text(name, &src) {
        panic!("{name}: {e}");
    }
}

#[test]
fn when_guard_of_handler() {
    lowers(
        "when_guard",
        "var x: u8 = 0
proc bump() { x += 1 }
fn big(n: u8) -> bool { return n > 3 }
scene S {
  on press a when big(x) { bump() }
  loop { yield }
}
start S",
    );
}

#[test]
fn when_trigger_of_handler() {
    lowers(
        "when_trigger",
        "var x: u8 = 0
fn big(n: u8) -> bool { return n > 3 }
scene S {
  when big(x) { x = 0 }
  every 3 { x += 1 }
  loop { yield }
}
start S",
    );
}

#[test]
fn kind_field_default_calls_fn() {
    lowers(
        "field_default",
        "fn two(n: u8) -> u8 { return n + 2 }
actor K 8x8 { v: u8 = two(3) }
scene S {
  spawn K(pos: (8, 8))
  loop { yield }
}
start S",
    );
}

#[test]
fn param_default_calls_fn() {
    lowers(
        "param_default",
        "var x: u8 = 0
fn two(n: u8) -> u8 { return n + 2 }
proc setx(v: u8 = two(1)) { x = v }
scene S {
  setx()
  loop { yield }
}
start S",
    );
}

#[test]
fn record_default_calls_fn() {
    lowers(
        "record_default",
        "var x: u8 = 0
fn two(n: u8) -> u8 { return n + 2 }
record R { a: u8, b: u8 = two(5) }
scene S {
  let r = R(a: 1)
  x = r.b
  loop { yield }
}
start S",
    );
}

#[test]
fn raster_band_calls_fn() {
    lowers(
        "raster",
        "var t: u8 = 0
fn sway(n: u8) -> u8 { return n & 7 }
raster r scroll.x {
  lines 0..64: sway(t)
}
scene S {
  raster r
  every frame { t += 1 }
  loop { yield }
}
start S",
    );
}

#[test]
fn finally_calls_proc() {
    lowers(
        "finally",
        "var x: u8 = 0
proc reset() { x = 0 }
scene S {
  race {
    wait 5
  } with {
    wait 10
  } finally { reset() }
  loop { yield }
}
start S",
    );
}

#[test]
fn task_spawned_by_task_calls_proc() {
    lowers(
        "task_task",
        "var x: u8 = 0
proc reset() { x = 0 }
task inner() { reset()
  yield }
task outer() { await inner()
  yield }
scene S {
  await outer()
  loop { yield }
}
start S",
    );
}

#[test]
fn global_initializer_calls_fn() {
    lowers(
        "global_init",
        "fn two(n: u8) -> u8 { return n + 2 }
var x: u8 = two(5)
scene S {
  x += 1
  loop { yield }
}
start S",
    );
}

#[test]
fn event_handler_calls_proc() {
    lowers(
        "event_handler",
        "var x: u8 = 0
event Hit(n: u8)
proc reset() { x = 0 }
scene S {
  on Hit(n) { reset() }
  emit Hit(3)
  loop { yield }
}
start S",
    );
}
