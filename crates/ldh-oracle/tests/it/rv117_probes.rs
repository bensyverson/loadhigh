//! Review rv117's probes of the backend's commits 6012d0df and 593e1784:
//! small programs lowered, emitted, built through gbcli and compared with
//! the interpreter (rv114_probes.rs ▸ must_agree). Each probe asserts what
//! the language requires, so a red probe is a finding.

use crate::rv114_probes::{must_agree, ticks};

/// Multi-byte `+`, `-` and the bitwise operators (W3 generalized) on
/// globals, three-address and in place, across 255/256, 65535/65536 and
/// the signed boundaries, with wrapping operators where they overflow.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv117_wide_arith_globals() {
    must_agree(
        "r117arith",
        r"game R117Arith { target: dmg, edition: 1 }
var a: u16 = 250
var b: u16 = 3
var c: u16 = 0
var d: u16 = 65530
var e: i16 = -5
var f: i16 = 0
var g: i16 = 32760
var p: u32 = 65530
var q: u32 = 0
var r: u32 = 4294967290
var x: u16 = 0
var y: u16 = 0
var z: u16 = 0
var h: i16 = 0
scene S {
  every frame {
    c = a + b
    f = e - g
    q = p + 7
    x = a & d
    y = a | 4096
    z = d ^ a
    h = e +% g
    d +%= b
    e += 1
    g +%= 2
    p +%= 1
    r +%= 1
    a = a + 1
  }
  loop { yield }
}
start S
",
        &ticks(14),
    );
}

/// The same rows on actor fields: the owner's (`Base`), a `for` item's
/// (`Base`) and the owner's from inside the `for` (`Saved`, F1).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv117_wide_arith_fields() {
    must_agree(
        "r117fields",
        r"game R117Fields { target: dmg, edition: 1 }
var t: u16 = 0
var u: i16 = 0
var v: u16 = 0
actor A 8x8 {
  k: u16 = 250
  m: i16 = -3
  every frame {
    k +%= 1
    m = m - 1
    for b in bs {
      b.w = b.w +% k
      b.s = m - b.s
      t = b.w
      u = b.s
      v = k +% b.w
    }
  }
}
actor B 8x8 {
  w: u16 = 65000
  s: i16 = 100
}
pool bs: B[2]
scene S {
  spawn A
  spawn B in bs
  loop { yield }
}
start S
",
        &ticks(10),
    );
}

/// Wide compares on fields (every row so far is on globals): the owner's,
/// an item's, the owner's through F1's saved base, against constants,
/// globals and each other.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv117_wide_compares_of_fields() {
    must_agree(
        "r117cmpf",
        r"game R117CmpF { target: dmg, edition: 1 }
var g: u16 = 260
var w1: u8 = 0
var w2: u8 = 0
var w3: u8 = 0
var w4: u8 = 0
var w5: u8 = 0
var w6: u8 = 0
var w7: u8 = 0
var w8: u8 = 0
actor A 8x8 {
  k: u16 = 252
  m: i16 = -4
  every frame {
    if k > 255 { w1 = 1 } else { w1 = 2 }
    if m >= 0 { w2 = 1 } else { w2 = 2 }
    if k < g { w3 = 1 } else { w3 = 2 }
    for b in bs {
      if b.w <= k { w4 = 1 } else { w4 = 2 }
      if m > b.s { w5 = 1 } else { w5 = 2 }
      if b.w == k { w6 = 1 } else { w6 = 2 }
      if k != 256 { w7 = 1 } else { w7 = 2 }
      if b.s < -1 { w8 = 1 } else { w8 = 2 }
      b.w +%= 1
      b.s +%= 1
    }
    k +%= 1
    m +%= 1
  }
}
actor B 8x8 {
  w: u16 = 254
  s: i16 = -2
}
pool bs: B[2]
scene S {
  spawn A
  spawn B in bs
  loop { yield }
}
start S
",
        &ticks(10),
    );
}

/// A compare of two integer types as a value, not a branch (`Set`):
/// `one_type` widens both to the type holding both.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv117_mixed_compare_as_a_value() {
    must_agree(
        "r117mixset",
        r"game R117MixSet { target: dmg, edition: 1 }
var u: u8 = 250
var s: i8 = -3
var v: u16 = 65531
var b1: bool = false
var b2: bool = false
var b3: bool = false
scene S {
  every frame {
    b1 = u > s
    b2 = s >= u
    b3 = v < s
    u +%= 1
    s +%= 1
    v +%= 1
  }
  loop { yield }
}
start S
",
        &ticks(12),
    );
}

/// `rand` over many ranges and many calls: the whole byte, a die, one
/// value, a range one short of the byte, a power of two.
#[test]
#[ignore = "pre-release: about 0.6 s alone; many rand calls on a ROM; rv117_every_n_periods keeps rv117 warm"]
fn prerelease_rv117_rand_ranges() {
    must_agree(
        "r117rand",
        r"game R117Rand { target: dmg, edition: 1 }
var r1: u8 = 0
var r2: u8 = 0
var r3: u8 = 0
var r4: u8 = 0
var r5: u8 = 0
var r6: u8 = 0
var r7: u8 = 0
scene S {
  every frame {
    r1 = rand(0, 255)
    r2 = rand(1, 6)
    r3 = rand(0, 0)
    r4 = rand(5, 5)
    r5 = rand(0, 254)
    r6 = rand(0, 127)
    r7 = rand(200, 255)
  }
  loop { yield }
}
start S
",
        &ticks(200),
    );
}

/// `abs`, `sign`, `min` and `max` at two bytes, and `% 2^k` on a `u8`.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv117_wide_value_forms() {
    must_agree(
        "r117wvals",
        r"game R117WVals { target: dmg, edition: 1 }
var s: i16 = -32700
var t: u16 = 65500
var a: i16 = 0
var g: i16 = 0
var lo: i16 = 0
var hi: u16 = 0
var gu: i8 = 0
var k: u8 = 250
var km: u8 = 0
scene S {
  every frame {
    a = abs(s)
    g = sign(s)
    lo = min(s, -300)
    hi = max(t, 300)
    gu = sign(t)
    km = k % 8
    s +%= 4000
    t +%= 7000
    k +%= 3
  }
  loop { yield }
}
start S
",
        &ticks(30),
    );
}

/// An `emit` in an `if` in a `for` body, and a `goto` after it (a
/// `while` in a handler that never waits is refused by the checker).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv117_emit_and_goto_in_an_if_in_a_for() {
    must_agree(
        "r117forif",
        r"game R117ForIf { target: dmg, edition: 1 }
var n: u8 = 0
var z: u8 = 0
var y: u8 = 0
actor A 8x8 {
  k: u8 = 9
  on ping { z += 1 }
  every frame {
    for b in bs {
      if b.q > 1 {
        emit ping
        y = k
        if n > 7 {
          goto T
        }
      }
      n += 1
    }
  }
}
actor B 8x8 { q: u8 = 2 }
pool bs: B[2]
scene S {
  spawn A
  spawn B in bs
  spawn B in bs
  loop { yield }
}
scene T {
  loop { yield }
}
start S
",
        &ticks(8),
    );
}

/// A spawn in a `for` body with wide arguments read from the item and the
/// owner.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv117_spawn_in_a_for_with_wide_args() {
    must_agree(
        "r117spawnfor",
        r"game R117SpawnFor { target: dmg, edition: 1 }
var done: u8 = 0
actor A 8x8 {
  k: u16 = 1000
  j: i16 = -7
  on press a {
    for b in bs {
      spawn C(w: b.w, v: k, s: j, x: b.q) in cs
    }
  }
}
actor B 8x8 {
  w: u16 = 300
  q: u8 = 4
}
actor C 8x8 {
  w: u16 = 0
  v: u16 = 0
  s: i16 = 0
  x: u8 = 0
}
pool bs: B[2]
pool cs: C[4]
scene S {
  spawn A
  spawn B in bs
  spawn B in bs
  loop { yield }
}
start S
",
        r#"{"ticks": 8, "keys": [[3, ["a"]], [4, []]], "pokes": []}"#,
    );
}

/// An `on hit` binder read after the handler waits: `hOther` holds the
/// other slot only while phase 4 is entering the handler; on the resume
/// (phase 3's walk) it is whatever phase 4 set last. Leaf NT1btM refuses
/// such a read by name (keeping the other slot in the trail record would
/// change every `on hit` record's layout), so this probe, which asserted
/// agreement, now asserts the refusal: the wrong code is no longer built.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv117_hit_binder_after_a_wait() {
    refused_by_name(
        "r117hitwait",
        r"game R117HitWait { target: dmg, edition: 1 }
var hits: u8 = 0
sprite dot 8x8 (d)
actor B 8x8 sprite dot {
  on hit C as c {
    wait 1
    c.k += 1
  }
}
actor C 8x8 sprite dot {
  k: u8 = 0
  every frame { hits = k }
}
actor D 8x8 sprite dot {
  k: u8 = 50
}
actor E 8x8 sprite dot {
  on hit D as d { d.k += 2 }
}
scene S {
  spawn B(pos: (10, 10))
  spawn C(pos: (12, 12))
  spawn D(pos: (80, 80))
  spawn E(pos: (82, 82))
  loop { yield }
}
start S
",
        "an `on hit` binder read after a wait",
    );
}

/// The same read before the wait of a loop that waits: its second pass
/// reads the binder after the first pass's wait.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv117_hit_binder_in_a_waiting_loop() {
    refused_by_name(
        "r117hitloop",
        r"game R117HitLoop { target: dmg, edition: 1 }
sprite dot 8x8 (d)
actor B 8x8 sprite dot {
  on hit C as c {
    loop {
      c.k += 1
      wait 1
    }
  }
}
actor C 8x8 sprite dot {
  k: u8 = 0
}
scene S {
  spawn B(pos: (10, 10))
  spawn C(pos: (12, 12))
  loop { yield }
}
start S
",
        "an `on hit` binder read after a wait",
    );
}

/// `and` and `or` as a value, not a branch: `expr_into` hands a `bool`
/// binary to `cond`, whose fallback is `Truthy(expr(e))`.
#[test]
fn rv117_and_as_a_value() {
    must_agree(
        "r117andval",
        r"game R117AndVal { target: dmg, edition: 1 }
var a: u8 = 0
var b: u8 = 5
var w: bool = false
var v: bool = false
scene S {
  every frame {
    w = a > 1 && b < 9
    v = a > 3 || b > 7
    a +%= 1
    b +%= 1
  }
  loop { yield }
}
start S
",
        &ticks(8),
    );
}

/// `every N` at 1, 2, 255 and 256, the timer starting at N + 1.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv117_every_n_periods() {
    must_agree(
        "r117every",
        r"game R117Every { target: dmg, edition: 1 }
var c1: u16 = 0
var c2: u16 = 0
var c3: u16 = 0
var c4: u16 = 0
scene S {
  every 1 { c1 += 1 }
  every 2 { c2 += 1 }
  every 255 { c3 += 1 }
  every 256 { c4 += 1 }
  loop { yield }
}
start S
",
        &ticks(780),
    );
}

/// Mixed signedness at four bytes: `u32` with `i16` and `i32` with `u16`,
/// both ways round.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv117_mixed_compares_at_four_bytes() {
    must_agree(
        "r117mix32",
        r"game R117Mix32 { target: dmg, edition: 1 }
var u: u32 = 65533
var s: i16 = -3
var i: i32 = -3
var h: u16 = 65533
var w1: u8 = 0
var w2: u8 = 0
var w3: u8 = 0
var w4: u8 = 0
var w5: u8 = 0
scene S {
  every frame {
    if u > s { w1 = 1 } else { w1 = 2 }
    if s >= u { w2 = 1 } else { w2 = 2 }
    if i < h { w3 = 1 } else { w3 = 2 }
    if h == i { w4 = 1 } else { w4 = 2 }
    if i > 65534 { w5 = 1 } else { w5 = 2 }
    u +%= 1
    s +%= 1
    i +%= 1
    h +%= 1
  }
  loop { yield }
}
start S
",
        &ticks(10),
    );
}

/// A wide field of an `on hit` binder, compared and added to, in a
/// handler that emits between its reads.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv117_wide_binder_field_across_an_emit() {
    must_agree(
        "r117hitwide",
        r"game R117HitWide { target: dmg, edition: 1 }
var w1: u8 = 0
var z: u8 = 0
sprite dot 8x8 (d)
actor B 8x8 sprite dot {
  on ping { z += 1 }
  on hit C as c {
    if c.k > 300 { w1 = 1 } else { w1 = 2 }
    emit ping
    c.k = c.k +% 7
  }
}
actor C 8x8 sprite dot {
  k: u16 = 290
}
actor D 8x8 sprite dot {
  on hit E as e { e.k = e.k +% 1 }
}
actor E 8x8 sprite dot {
  k: u16 = 9
}
scene S {
  spawn B(pos: (10, 10))
  spawn C(pos: (12, 12))
  spawn D(pos: (80, 80))
  spawn E(pos: (82, 82))
  loop { yield }
}
start S
",
        &ticks(8),
    );
}

/// `guard let` of a single kind twice: the second finds the slot taken
/// and runs its `else`; the reference's fields read the one slot.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv117_guard_let_spawn_when_full() {
    must_agree(
        "r117guard",
        r"game R117Guard { target: dmg, edition: 1 }
var full: u8 = 0
var seen: u16 = 0
actor H 8x8 {
  k: u16 = 500
  every frame { k +%= 3 }
}
scene S {
  wait 1
  guard let h = spawn H(pos: (1, 2), k: 700) else { goto S }
  seen = h.k
  wait 2
  guard let g = spawn H(pos: (3, 4)) else {
    full = 1
    loop { yield }
  }
  seen = g.k
  loop { yield }
}
start S
",
        &ticks(8),
    );
}

/// `source` is refused by ldh-lower, the refusal naming `why`.
pub(crate) fn refused_by_name(name: &str, source: &str, why: &str) {
    let file = format!("{name}.ldh");
    let parses = vec![ldh_syntax::check(&file, source)];
    let checked = ldh_check::check(&parses);
    assert!(checked.runnable().is_some(), "{name} does not check");
    match ldh_lower::lower(&checked) {
        Err(e) => assert!(e.to_string().contains(why), "{name}: {e}"),
        Ok(_) => panic!("{name}: lowered, not refused for {why}"),
    }
}
