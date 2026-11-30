//! Programs both checkers accept that `ldh build` once refused by name: each
//! builds and agrees with the interpreter.

use crate::rv114_probes::{must_agree, ticks};

/// `==` and `!=` of two arrays compare element by element (04 §6), from
/// `var`s, literals and constants, as a branch and as a value.
#[test]
fn array_equality_of_vars_literals_and_constants() {
    must_agree(
        "bs-arr-eq",
        r"game ArrEq { target: dmg, edition: 1 }
let LAST: u8[3] = [1, 2, 4]
var a: u8[3] = [1, 2, 3]
var b: u8[3] = [1, 2, 3]
var i: u8 = 0
var same: u8 = 0
var differ: u8 = 0
var lit: u8 = 0
var consts: u8 = 0
var both: bool = false
scene S {
  loop {
    if a == b { same += 1 } else { differ += 1 }
    if [1, 2, 3] != a { lit += 1 }
    if a == LAST { consts += 1 }
    both = !(a != b) && a == a
    i += 1
    if i == 2 { a[2] = 4 }
    if i == 3 { b[2] = 4 }
    if i == 5 { b[0] = 9 }
    yield
  }
}
start S
",
        &ticks(8),
    );
}

/// Wider and signed elements, vectors and records as elements, and an array
/// inside an array: each leaf compares, the high bytes too.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_array_equality_of_wide_and_compound_elements() {
    must_agree(
        "bs-arr-wide",
        r"game ArrWide { target: dmg, edition: 1 }
record R { a: u8, b: i16 }
enum E { x, y, z }
var w: u16[2] = [300, 400]
var s: i8[2] = [-1, 5]
var p: v2[2] = [(1, 2), (3, 4)]
var r: R[2] = [R(a: 1, b: -2), R(a: 3, b: 4)]
var g: u8[2][2] = [[1, 2], [3, 4]]
var e: E[2] = [E.x, E.z]
var big: u8[300]
var twin: u8[300]
var i: u8 = 0
var n: u16 = 0
scene S {
  loop {
    if w == [300, 400] { n += 1 }
    if s == [-1, 5] { n += 2 }
    if p == [(1, 2), (3, 4)] { n += 4 }
    if r == [R(a: 1, b: -2), R(a: 3, b: 4)] { n += 8 }
    if g == [[1, 2], [3, 4]] { n += 16 }
    if e != [E.x, E.z] { n += 32 }
    if big == twin { n += 256 }
    if i == 7 { twin[299] = 1 }
    if g[0] == g[i % 2] { n += 64 }
    if g[i % 2] == g[(i + 1) % 2] { n += 128 }
    i += 1
    if i == 1 { w[1] = 144 }
    if i == 2 { s[0] = -5 }
    if i == 3 { p[1].y = 260 }
    if i == 4 { r[1].b = 260 }
    if i == 5 { g[1] = [1, 2] }
    if i == 6 { e[1] = E.y }
    yield
  }
}
start S
",
        &ticks(9),
    );
}

/// The places an array lives: an actor's field (its own, another's, a
/// `for` item's), a scene field, a record's field, a local, a parameter by
/// address and a `fn`'s result, two calls of one `fn` among them; and a
/// `wait until` on one.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_array_equality_wherever_the_array_lives() {
    must_agree(
        "bs-arr-places",
        r"game ArrPlaces { target: dmg, edition: 1 }
record R { cells: u8[3] }
var want: u8[3] = [1, 2, 3]
var r: R = R(cells: [1, 2, 3])
var n: u16 = 0
var m: u16 = 0
var k: u16 = 0
var woke: bool = false
var ar: T?[2] = [none, none]
var br: T?[2] = [none, none]
fn row(from: u8) -> u8[3] { return [from, from + 1, from + 2] }
fn same(x: u8[3], y: u8[3]) -> bool { return x == y }
proc both(x: u8[3]) { if x == r.cells { n += 1 } }
actor T 8x8 {
  cells: u8[3] = [1, 2, 3]
  loop {
    if self.cells == want { n += 2 }
    if cells != r.cells { n += 4 }
    yield
  }
}
pool ts: T[2]
scene S {
  mine: u8[3] = [1, 2, 3]
  spawn T() in ts
  spawn T() in ts
  every frame {
    for t in ts { if t.cells == mine { m += 1 } }
    if let a = ts.first { if a.cells == want { m += 100 } }
  }
  loop {
    let l: u8[3] = [want[0], want[1], want[2]]
    if l == mine { k += 1 }
    if row(1) == row(1) { k += 2 }
    if row(1) != row(2) { k += 4 }
    if row(want[0]) == want { k += 8 }
    if same(l, r.cells) { k += 16 }
    if same(row(2), mine) { k += 32 }
    both(mine)
    both(want)
    if ar == br { k += 64 }
    if let t = ts.first { ar[1] = t }
    if ar != br { k += 128 }
    br[1] = ar[1]
    if ar == br { k += 256 }
    br[1] = none
    yield
    want[2] = 9
    yield
    mine[0] = 7
    r.cells[0] = 7
    yield
    for t in ts { t.cells = [7, 2, 3] }
    wait until mine == r.cells
    woke = true
    loop { yield }
  }
}
start S
",
        &ticks(8),
    );
}

/// Where an actor can end, no array holds references, so a compare of two is
/// refused by name already.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_array_equality_of_references_where_actors_end_is_still_refused() {
    crate::rv114_probes::agrees_or_is_refused(
        "bs-arr-refs",
        r"game ArrRefs { target: dmg, edition: 1 }
var n: u8 = 0
actor T 8x8 { loop { yield } }
pool ts: T[2]
var a: T?[2] = [none, none]
var b: T?[2] = [none, none]
scene S {
  spawn T() in ts
  yield
  if let t = ts.first { a[0] = t; kill t }
  loop {
    if a == b { n += 1 }
    yield
  }
}
start S
",
        &ticks(4),
        "an array of references to actors where an actor can end",
    );
}

/// An `if` expression of a union, a record, a vector or an array, into a
/// `var`, a local, an argument, an operand and a `match`.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_if_of_a_union_record_vector_or_array() {
    must_agree(
        "bs-if-values",
        r"game IfValues { target: dmg, edition: 1 }
union U { A(n: u16), B(a: u8, b: u8), C }
record R { a: u8, w: u16, p: v2 }
let PICK: R = if 2 > 1 { R(a: 7, w: 700, p: (1, 2)) } else { R(a: 8, w: 800, p: (3, 4)) }
var i: u8 = 0
var u: U = U.C
var r: R = R(a: 0, w: 0, p: (0, 0))
var q: R = R(a: 0, w: 0, p: (0, 0))
var p: v2 = (0, 0)
var arr: u16[2] = [0, 0]
var sum: u16 = 0
var k: R = R(a: 0, w: 0, p: (0, 0))
fn weigh(u: U) -> u16 {
  match u {
    .A(n) => { return n }
    .B(a, b) => { return a as u16 + b as u16 }
    .C => { return 1 }
  }
}
fn total(r: R) -> u16 { return r.w + r.a as u16 }
fn make(n: u8) -> R { return R(a: n, w: n as u16 * 300, p: (n as px, 1)) }
fn pick(c: bool) -> U { return if c { U.A(n: 999) } else { U.B(a: 4, b: 5) } }
fn first(a: u16[2]) -> u16 { return a[0] }
scene S {
  loop {
    let c = i % 2 == 0
    u = if c { U.A(n: 300 + i as u16) } else if i == 3 { U.C } else { U.B(a: i, b: 9) }
    r = if c { make(i) } else { R(a: i, w: r.w + 1, p: (5, 6)) }
    r = if i == 2 { make(r.a + 1) } else { r }
    p = if c { (1, 2) } else { p + (3, 3) }
    p += (if c { 1 } else { 0 }, 1)
    arr = if c { [i as u16, 500] } else { [arr[1], arr[0]] }
    let l = if c { r } else { make(9) }
    let m = if c { u } else { pick(false) }
    sum = weigh(if c { u } else { U.A(n: 7) })
    sum += total(if i > 1 { l } else { make(2) })
    sum += total(if c { make(1) } else { make(2) }) + weigh(m)
    sum += (if c { r } else { l }).w
    sum += weigh(pick(c)) + first(if c { arr } else { [3, 4] })
    if (if c { r } else { q }) == r { sum += 1000 }
    match if c { m } else { u } {
      .A(n) => {
        let a: u16 = sum *% 3
        sum = a +% n
      }
      .B(a, b) => { sum += a as u16 + b as u16 }
      .C => {}
    }
    q = r
    k = PICK
    i += 1
    yield
  }
}
start S
",
        &ticks(7),
    );
}

/// The same value where its storage outlives a wait or a call: a local read
/// after a `wait`, an actor's and a scene's field, a spawn's argument, a
/// proc's local, and a record holding a reference where an actor can end.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_if_of_a_composite_kept_across_waits_and_calls() {
    must_agree(
        "bs-if-kept",
        r"game IfKept { target: dmg, edition: 1 }
union U { A(n: u16), B }
record R { a: u8, w: u16 }
record H { who: T?, n: u8 }
var i: u8 = 0
var w: u16 = 0
var v: u16 = 0
var x: u16 = 0
actor T 8x8 {
  r: R = R(a: 1, w: 2)
  loop { yield }
}
actor Q 8x8 {
  seed: R
  u: U = U.B
  loop {
    u = if seed.a > 2 { U.A(n: seed.w) } else { U.B }
    yield
  }
}
pool ts: T[2]
pool qs: Q[2]
proc put(c: bool) {
  let r = if c { R(a: 3, w: 4000) } else { R(a: 5, w: 6000) }
  w += r.w + r.a as u16
}
fn pick(c: bool, r: R) -> R { return if c { r } else { R(a: 9, w: 9) } }
scene S {
  kept: R = R(a: 0, w: 0)
  spawn T() in ts
  spawn Q(seed: if w == 0 { R(a: 3, w: 1234) } else { R(a: 1, w: 1) }) in qs
  yield
  if let t = ts.first {
    t.r = if i == 0 { R(a: 7, w: 700) } else { t.r }
  }
  every frame {
    if let q = qs.first { match q.u {
      .A(n) => { x = n }
      .B => { x = 1 }
    } }
    if let t = ts.first { v = t.r.w }
  }
  loop {
    let c = i % 2 == 0
    let l = if c { R(a: i, w: 100 + i as u16) } else { pick(c, kept) }
    kept = if c { l } else { pick(true, l) }
    put(c)
    var m: U = if c { U.A(n: l.w) } else { U.B }
    wait 1
    w += l.w + kept.w
    match m {
      .A(n) => { w += n }
      .B => {}
    }
    let h = if c { H(who: ts.first, n: 1) } else { H(who: none, n: 2) }
    if let t = h.who { w += t.r.w }
    w += h.n as u16
    i += 1
    if i == 3 { for t in ts { kill t } }
    yield
  }
}
start S
",
        &ticks(14),
    );
}

/// Past the HRAM temporaries: inside a construction, a loop over the
/// value and a `wait until`, with a call on each side.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_if_of_a_composite_inside_other_forms() {
    must_agree(
        "bs-if-forms",
        r"game IfForms { target: dmg, edition: 1 }
record R { a: u16, b: u16, c: u16, d: u16 }
record Two { x: R, y: R, n: u8 }
union U { A(r: R), B }
var i: u8 = 0
var sum: u16 = 0
var t: Two = Two(x: R(a: 0, b: 0, c: 0, d: 0), y: R(a: 0, b: 0, c: 0, d: 0), n: 0)
var u: U = U.B
var own: u8[4] = [9, 8, 7, 6]
var woke: u8 = 0
fn make(n: u16) -> R { return R(a: n, b: n + 1, c: n + 2, d: n + 3) }
fn total(r: R) -> u16 { return r.a + r.b + r.c + r.d }
fn both(x: R, y: R) -> u16 { return total(x) * 3 + total(y) }
scene S {
  every frame { i += 1 }
  loop {
    let c = i % 2 == 0
    t = Two(x: if c { make(100) } else { make(200) }, y: if c { make(sum % 50) } else { t.x }, n: (if c { own } else { [1, 2, 3, 4] })[1])
    u = U.A(r: if c { t.y } else { make(7) })
    sum = both(if c { make(1) } else { make(2) }, if c { t.x } else { make(300) })
    for v in if c { own } else { [1, 1, 1, 1] } { sum += v as u16 }
    match u {
      .A(r) => { sum += total(r) }
      .B => {}
    }
    wait until (if i > 3 { own } else { [0, 0, 0, 0] }) == own
    woke += 1
    yield
  }
}
start S
",
        &ticks(12),
    );
}

/// A constant array of `none` references, read where actors can end: at a
/// computed index and a constant one, nested, and walked by a `for`.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_constant_none_references_where_actors_end() {
    must_agree(
        "bs-none-refs",
        r"game NoneRefs { target: dmg, edition: 1 }
actor T 8x8 {
  hp: u8 = 3
  loop { yield }
}
pool ts: T[2]
let NO: T?[3] = [none, none, none]
let GRID: T?[2][2] = [[none, none], [none, none]]
var i: u8 = 0
var n: u16 = 0
var last: T?
fn is_none(t: T?) -> bool { return t == none }
fn at(k: u8) -> u8 { return k % 3 }
scene S {
  spawn T() in ts
  yield
  if let t = ts.first {
    last = t
    kill t
  }
  loop {
    if NO[i % 3] == none { n += 1 }
    if NO[1] == none { n += 2 }
    if is_none(NO[at(i)]) { n += 4 }
    last = NO[at(i + 1)]
    if last == none { n += 8 }
    if let t = NO[i % 3] { n += t.hp as u16 } else { n += 16 }
    if GRID[i % 2][(i + 1) % 2] == none { n += 32 }
    for x in NO { if x == none { n += 64 } }
    i += 1
    yield
  }
}
start S
",
        &ticks(6),
    );
}

/// A local array of references (and one nested, and one inside a record)
/// read after a `wait`, where no actor ends; and a handler's record local.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_locals_of_references_and_records_kept_across_a_wait() {
    must_agree(
        "bs-ref-locals",
        r"game RefLocals { target: dmg, edition: 1 }
record R { a: u8 }
record Pair { two: T?[2], n: u8 }
event Ping(k: u8)
var w: u16 = 0
var got: u16 = 0
actor T 8x8 {
  hp: u8 = 3
  loop { yield }
}
actor H 8x8 {
  sum: u16 = 0
  on Ping(k) {
    var r: R = R(a: k)
    wait 2
    r.a += 1
    sum += r.a as u16
  }
  loop { yield }
}
pool ts: T[3]
pool hs: H[2]
var out: T?[3] = [none, none, none]
fn first(f: T?[3]) -> u8 {
  if let t = f[0] { return t.hp }
  return 100
}
scene S {
  spawn T(hp: 7) in ts
  spawn T(hp: 9) in ts
  spawn H() in hs
  yield
  out[0] = ts.first
  emit Ping(k: 3)
  every frame { if let h = hs.first { got = h.sum } }
  loop {
    var f = out
    let g: T?[2][2] = [[out[0], none], [none, out[0]]]
    let p = Pair(two: [none, out[0]], n: 4)
    wait 1
    w += first(f) as u16
    if let t = f[(w % 3) as u8] { t.hp +%= 1 }
    f[1] = f[0]
    if let t = g[1][1] { w += t.hp as u16 }
    wait 1
    if let t = p.two[1] { w += t.hp as u16 + p.n as u16 }
    if let t = f[1] { w += t.hp as u16 }
    for x in f { if let t = x { w += t.hp as u16 } }
    out[0] = none
    wait 1
    w += first(f) as u16 + first(out) as u16
    out[0] = ts.first
    yield
  }
}
start S
",
        &ticks(12),
    );
}

/// The same array walked after a wait, read by a `wait until`, a `race`'s
/// branch and `finally`, two actors each with its own.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_local_reference_arrays_across_walks_races_and_finals() {
    must_agree(
        "bs-ref-walks",
        r"game RefWalks { target: dmg, edition: 1 }
var w: u16 = 0
var n: u8 = 0
actor T 8x8 {
  hp: u8 = 3
  loop { yield }
}
actor U 8x8 {
  k: u8
  loop {
    let mine: T?[2] = if k == 0 { [ts.first, none] } else { [none, ts.first] }
    wait 1
    for x in mine {
      if let t = x { w += t.hp as u16 + k as u16 * 50 }
    }
    wait 1
    if let t = mine[k] { w += t.hp as u16 }
    yield
  }
}
pool ts: T[2]
pool us: U[2]
scene S {
  every frame { n += 1 }
  spawn T(hp: 7) in ts
  spawn U(k: 0) in us
  spawn U(k: 1) in us
  yield
  loop {
    let f: T?[2] = [none, ts.first]
    race {
      wait 3
    } with {
      wait until f[n % 2] != none
      w += 1000
    } finally {
      if let t = f[1] { w += t.hp as u16 * 10 }
    }
    if let t = f[1] { w += t.hp as u16 }
    wait 1
  }
}
start S
",
        &ticks(14),
    );
}

/// Where an actor can end, an array of references still has no room for
/// generations, kept across a wait or not.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_local_reference_array_where_actors_end_is_still_refused() {
    crate::rv114_probes::agrees_or_is_refused(
        "bs-ref-locals-end",
        r"game RefEnd { target: dmg, edition: 1 }
var w: u16 = 0
actor T 8x8 {
  hp: u8 = 3
  loop { yield }
}
pool ts: T[2]
scene S {
  spawn T() in ts
  yield
  let f: T?[2] = [ts.first, none]
  wait 1
  if let t = ts.first { kill t }
  wait 1
  if let t = f[0] { w += t.hp as u16 }
  loop { yield }
}
start S
",
        &ticks(6),
        "this record- or vector-typed local",
    );
}

/// A large array (an actor's record is within one page, memory.rs, so no
/// field passes what temporaries hold) copied whole out of and into the
/// field through a held reference.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_large_field_array_through_a_held_reference() {
    must_agree(
        "bs-big-field",
        r"game BigField { target: dmg, edition: 1 }
var got: u8[100]
var n: u8 = 0
var sum: u16 = 0
actor T 8x8 {
  k: u8
  big: u8[100]
  loop { yield }
}
pool ts: T[2]
fn total(x: u8[100]) -> u16 {
  var s: u16 = 0
  for v in x { s +%= v as u16 }
  return s
}
var mine: u8[100]
scene S {
  spawn T(k: 1) in ts
  yield
  if let t = ts.first {
    got[0] = 1
    got[63] = 2
    got[64] = 3
    got[99] = 4
    t.big = got
    got[0] = 9
    got[99] = 9
  }
  wait 4
  if let t = ts.first {
    got = t.big
    mine = t.big
    n = 1
  }
  wait 4
  if let t = ts.first {
    mine[98] = 77
    t.big = mine
  }
  wait 4
  if let t = ts.first {
    got = t.big
    n = 2
  }
  loop { yield }
}
start S
",
        &ticks(30),
    );
}
