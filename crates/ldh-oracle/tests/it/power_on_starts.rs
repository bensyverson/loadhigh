//! Leaf 63CJa6: computed power-on starts on the ROM (04 ▸ Power-on). A
//! `var` whose start the lowering cannot fold to numbers, and a top-level
//! `let` that does not fold, are computed by code power-on runs before
//! tick 0: every such constant first, then the `var`s in start order (std
//! modules' first, then the program's, file by file, declaration order).
//! Built through gbcli and compared with the interpreter from tick 0.

use crate::rv114_probes::{must_agree, ticks};

/// A `var` started from a `fn` call, one from another `var`, and one
/// from a non-folding `let`, each read in a script and traced from tick 0.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_var_started_from_a_fn_call_agrees_from_tick_0() {
    must_agree(
        "start-fn",
        r"game StartFn { target: dmg, edition: 1 }
fn triple(n: u8) -> u8 {
  return n * 3
}
var a: u8 = triple(7)
var b: u16 = (triple(2) as u16) * 100
var t: u8 = 0
scene S {
  every frame {
    t = a + 1
    a += 1
  }
  loop { yield }
}
start S
",
        &ticks(4),
    );
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_var_started_from_another_var_agrees_from_tick_0() {
    must_agree(
        "start-var",
        r"game StartVar { target: dmg, edition: 1 }
var z: u8 = 3
var a: u8 = z + 1
var w: i16 = -500
var v: i16 = w * 2 + (a as i16)
var c: u8 = a * a
var arr: u8[3] = [z, a * 2, 7]
var k: u8 = 0
scene S {
  every frame {
    c += a
    k = arr[c % 3] + arr[1]
  }
  loop { yield }
}
start S
",
        &ticks(3),
    );
}

/// A `let` the lowering cannot fold, computed once at power-on into
/// memory and read by a script; one read through another such `let`; and
/// one read only inside a `fn`.
#[test]
fn a_non_folding_let_read_in_a_script_agrees_from_tick_0() {
    must_agree(
        "start-let",
        r"game StartLet { target: dmg, edition: 1 }
let K: i8 = 4
fn twice() -> i8 {
  return K + K
}
fn plus(n: u8, m: u8) -> u8 {
  return n + m
}
let T: i8 = twice()
let U: i8 = T * 3
let P: u8 = plus(40, 2)
let F: u8 = plus(G, 1)
let G: u8 = plus(5, P)
fn read_p() -> u8 {
  return P + F
}
var x: i8 = 0
var y: u8 = 0
var n: u8 = 0
scene S {
  every frame {
    x = T + U
    y = read_p() + n
    n += 1
  }
  loop { yield }
}
start S
",
        &ticks(3),
    );
}

/// A record `var` started from a `fn` call, and a record built from a
/// computed field.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_record_var_started_by_code_agrees() {
    must_agree(
        "start-record",
        r"game StartRecord { target: dmg, edition: 1 }
record P { x: u8, y: u8 = 4 }
fn at(n: u8) -> P {
  return P(x: n, y: n + 1)
}
var z: u8 = 9
var p: P = at(5)
var q: P = P(x: z)
scene S {
  every frame {
    p.x += 1
    q.y += q.x
  }
  loop { yield }
}
start S
",
        &ticks(3),
    );
}

/// A program `var` reads a std module's, which starts first (04 ▸
/// Power-on, Revision 620): `std.sound`'s `mix_master`.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_program_var_started_from_a_std_var_agrees() {
    must_agree(
        "start-std",
        r"game StartStd { target: dmg, edition: 1 }
use std.sound
var m: u8 = sound.mix_master
var k: u8 = 0
scene S {
  every frame { k = m }
  loop { yield }
}
start S
",
        &ticks(2),
    );
}
