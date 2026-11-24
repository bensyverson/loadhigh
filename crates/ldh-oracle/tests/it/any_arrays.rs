//! Leaf qyEY4k: `any(arr, pred)` and `all(arr, pred)` over an array (03 ▸
//! A protocol as the set of its live conformers, Revision 115; ldh-interp
//! builtins.rs ▸ any_all): `pred` with `it` each element in index order,
//! left on the first element that settles the answer. The ROM walks the
//! array in place with a byte counter (ldh-lower any_arrays.rs). Names
//! carry the `aa-` prefix: must_agree's work folder is shared by name.

use crate::rv114_probes::{must_agree, ticks};

/// The RPG's form, `any(foes, it.hp > 0)` in a `fn`, beside `all` over the
/// same records, a compound predicate, scalars, a parameter and a
/// condition, while the elements change tick by tick.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_any_and_all_over_record_and_scalar_arrays_agree() {
    must_agree(
        "aa-forms",
        r"game AaForms { target: dmg, edition: 1 }
record Foe { hp: u8, atk: u8 }
var foes: Foe[3] = [Foe(hp: 1, atk: 2), Foe(hp: 0, atk: 1), Foe(hp: 2, atk: 3)]
var xs: u8[4] = [1, 5, 2, 9]
var t: u8 = 0
var a: bool = false
var b: bool = false
var c: bool = false
var d: bool = false
var e: bool = false
var n: u8 = 0
fn foes_alive() -> bool { return any(foes, it.hp > 0) }
fn all_strong() -> bool { return all(foes, it.atk >= 2) }
fn big(ys: u8[4], k: u8) -> bool { return any(ys, it > k) }
scene S {
  every frame {
    t +%= 1
    foes[(t % 3) as foes.Index].hp = (t / 3) % 2
    foes[((t + 1) % 3) as foes.Index].atk = t % 4
    xs[(t % 4) as xs.Index] = t % 11
    a = foes_alive()
    b = all_strong()
    c = any(foes, it.hp > 0 && it.atk == 3)
    d = all(xs, it < 9)
    e = big(xs, 8)
    if any(xs, it == 7) { n +%= 1 }
  }
  loop { yield }
}
start S
",
        &ticks(40),
    );
}

/// Nested records and a signed element; a walk inside a pool's `for` body,
/// its predicate reading the `for` item.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_any_over_nested_records_and_inside_a_pool_walk_agrees() {
    must_agree(
        "aa-nested",
        r"game AaNested { target: dmg, edition: 1 }
record Stat { cur: i8, max: i8 }
record Unit { id: u8, st: Stat }
var us: Unit[3] = [Unit(id: 1, st: Stat(cur: -2, max: 4)), Unit(id: 2, st: Stat(cur: 3, max: 3)), Unit(id: 3, st: Stat(cur: 0, max: 5))]
var t: u8 = 0
var full: bool = false
var low: bool = false
var hits: u8 = 0
actor B 8x8 {
  v: u8 = 0
  loop { yield }
}
pool bs: B[2]
scene S {
  spawn B(v: 2) in bs
  spawn B(v: 5) in bs
  every frame {
    t +%= 1
    us[(t % 3) as us.Index].st.cur = (t as i8) % 7 - 3
    full = all(us, it.st.cur == it.st.max || it.id == 2)
    low = any(us, it.st.cur < 0)
    for b in bs {
      if any(us, it.id == b.v % 4 && it.st.cur > 0) { hits +%= 1 }
    }
  }
  loop { yield }
}
start S
",
        &ticks(30),
    );
}

/// 256 elements: the byte counter wraps to 0 at the end, and only the last
/// element settles `any`; a predicate that would divide by zero past the
/// element that settles it is never evaluated there.
#[test]
fn any_over_256_elements_and_its_short_circuit_agree() {
    must_agree(
        "aa-edges",
        r"game AaEdges { target: dmg, edition: 1 }
var big: u8[256]
var ds: u8[3] = [20, 0, 0]
var t: u8 = 0
var last: bool = false
var none_big: bool = false
var stop: bool = false
var stop_any: bool = false
scene S {
  every frame {
    t +%= 1
    big[255] = t % 2
    last = any(big, it == 1)
    none_big = all(big, it == 0)
    stop = all(ds, 10 / it > 1)
    stop_any = any(ds, 40 / it > 1)
  }
  loop { yield }
}
start S
",
        &ticks(12),
    );
}
