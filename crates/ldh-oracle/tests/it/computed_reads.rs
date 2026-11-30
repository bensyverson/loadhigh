//! Issue d6NIW9: a computed index into an array a script holds, or into a
//! scene's or an actor's field, which `ldh check` and `ldh run` accept. The
//! ROM must build each and agree with the interpreter.

use std::collections::BTreeMap;

use ldh_gb::{BankPlan, Place, Unit};

use crate::banks_rom::{agrees, lowered};
use crate::built_roms::build;
use crate::rv114_probes::{must_agree, ticks};
use crate::support::{gbcli, workdir};

/// The smoke: a local held in temporaries, one kept across a wait, an
/// actor's field and a scene's, each read and compounded at a computed
/// index.
#[test]
fn computed_reads_of_locals_and_fields_agree() {
    must_agree(
        "computed-smoke",
        r"game ComputedSmoke { target: dmg, edition: 1 }
var n: u8 = 0
var seen: u16 = 0
var kept: u16 = 0
var told: u16 = 0
actor A 8x8 {
  own: u8[4] = [3, 1, 4, 1]
  loop {
    var a: u8[4] = [10, 20, 30, 40]
    wait 1
    a[n % 4] +%= own[(n +% 1) % 4]
    own[n % 4] +%= a[n % 4]
    kept +%= a[(n +% 3) % 4] as u16 +% own[n % 4] as u16
    yield
  }
}
scene S {
  hits: u8[5] = [9, 8, 7, 6, 5]
  spawn A()
  every frame {
    var t: u8[6] = [1, 2, 3, 4, 5, 6]
    t[n % 6] = n
    t[(n +% 2) % 6] +%= t[n % 6]
    hits[n % 5] +%= t[(n +% 2) % 6]
    seen +%= t[(n +% 1) % 6] as u16 +% t[(n +% 2) % 6] as u16
    told +%= hits[(n +% 1) % 5] as u16
    n +%= 1
  }
  loop { yield }
}
start S
",
        &ticks(14),
    );
}

/// A callee numbers its locals from 0 as its caller does: one lowered in
/// place or awaited between a local's `let` and its computed index must not
/// take the local's name (review rvidx F1).
#[test]
fn a_call_that_binds_locals_leaves_the_callers_held_local_alone() {
    must_agree(
        "computed-after-call",
        r"game ComputedAfterCall { target: dmg, edition: 1 }
event Ping
var n: u8 = 0
var w: u16 = 0
proc placed() {
  let z: u8 = n +% 1
  emit Ping
  w +%= z as u16
}
task waited() {
  let z: u8 = n +% 2
  wait 1
  w +%= z as u16
}
scene S {
  on Ping { w +%= 100 }
  every frame {
    var a: u8[4] = [1, 2, 3, 4]
    placed()
    a[n % 4] +%= 5
    w +%= a[(n +% 1) % 4] as u16 +% a[n % 4] as u16
  }
  loop {
    var b: u8[3] = [7, 8, 9]
    await waited()
    b[n % 3] +%= 1
    w +%= b[(n +% 1) % 3] as u16 +% b[n % 3] as u16
    n +%= 1
    yield
  }
}
start S
",
        &ticks(10),
    );
}

/// Every element type, in a local held in temporaries and in one of its
/// elements' compounds.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_held_locals_of_every_element_type() {
    must_agree(
        "computed-held-types",
        r#"game ComputedHeldTypes { target: dmg, edition: 1 }
record R { k: u8, v: u16 }
var n: u8 = 0
var w: u16 = 0
var s: i16 = 0
var q: u32 = 0
var f: fx = 0.0
var b: u8 = 0
var px: u8 = 0
var rk: u16 = 0
var g: u16 = 0
var deep: u16 = 0
var msg: text = "-"
scene S {
  every frame {
    var a: u16[3] = [1000, 2000, 3000]
    var c: i16[3] = [-300, 2, 3]
    var d: u32[3] = [70000, 2, 3]
    var e: fx[3] = [1.5, 2.0, 3.0]
    var h: bool[3] = [true, false, true]
    var v: v2[3] = [(1, 2), (3, 4), (5, 6)]
    var r: R[3] = [R(k: 1, v: 2), R(k: 3, v: 4), R(k: 5, v: 6)]
    var box: R = R(k: 7, v: 8)
    var grid: u8[2][3] = [[1, 2, 3], [4, 5, 6]]
    let words: text[3] = ["aa", "bb", "cc"]
    let i = n % 3
    let j = (n +% 1) % 3
    a[i] += 7
    w +%= a[i] +% a[j]
    c[i] -= 7
    s +%= c[i] +% c[j]
    d[i] +%= 100000
    q +%= d[i] +% d[j]
    e[i] += 0.25
    f += e[i] + e[j]
    h[i] = !h[i]
    if h[i] { b +%= 1 }
    if h[j] { b +%= 3 }
    v[i] += (1, 1)
    v[j].x += 2
    let pt = v[j]
    px +%= pt.x as u8 +% v[i].y as u8
    r[i].v += 10
    let one = r[i]
    r[j] = one
    r[j].k +%= n
    rk +%= r[j].v +% r[j].k as u16 +% r[i].k as u16
    box.v += 1
    r[i] = box
    g +%= r[i].v +% r[i].k as u16
    grid[n % 2][i] +%= n
    let row = grid[n % 2]
    deep +%= row[j] as u16 +% grid[(n +% 1) % 2][i] as u16
    msg = words[i]
    n +%= 1
  }
  loop { yield }
}
start S
"#,
        &ticks(12),
    );
}

/// The same types as fields of an actor and of its scene.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_owner_fields_of_every_element_type() {
    must_agree(
        "computed-field-types",
        r#"game ComputedFieldTypes { target: dmg, edition: 1 }
record R { k: u8, v: u16 }
record Box { tag: u8, xs: u8[3] }
var n: u8 = 0
var w: u16 = 0
var s: i16 = 0
var q: u32 = 0
var f: fx = 0.0
var b: u8 = 0
var px: u8 = 0
var rk: u16 = 0
var deep: u16 = 0
var msg: text = "-"
var from: u16 = 0
actor A 8x8 {
  a: u16[3] = [1000, 2000, 3000]
  c: i16[3] = [-300, 2, 3]
  d: u32[3] = [70000, 2, 3]
  e: fx[3] = [1.5, 2.0, 3.0]
  h: bool[3] = [true, false, true]
  v: v2[3] = [(1, 2), (3, 4), (5, 6)]
  r: R[3] = [R(k: 1, v: 2), R(k: 3, v: 4), R(k: 5, v: 6)]
  box: Box = Box(tag: 1, xs: [4, 5, 6])
  grid: u8[2][3] = [[1, 2, 3], [4, 5, 6]]
  words: text[3] = ["aa", "bb", "cc"]
  loop {
    let i = n % 3
    let j = (n +% 1) % 3
    a[i] += 7
    w +%= a[i] +% a[j]
    c[i] -= 7
    s +%= c[i] +% c[j]
    d[i] +%= 100000
    q +%= d[i] +% d[j]
    e[i] += 0.25
    f += e[i] + e[j]
    h[i] = !h[i]
    if h[i] { b +%= 1 }
    if h[j] { b +%= 3 }
    v[i] += (1, 1)
    v[j].x += 2
    let pt = v[j]
    px +%= pt.x as u8 +% v[i].y as u8
    r[i].v += 10
    let one = r[i]
    r[j] = one
    r[j].k +%= n
    rk +%= r[j].v +% r[j].k as u16 +% r[i].k as u16
    box.xs[i] +%= n
    grid[n % 2][i] +%= box.xs[j]
    let row = grid[n % 2]
    deep +%= row[j] as u16 +% grid[(n +% 1) % 2][i] as u16
    msg = words[i]
    n +%= 1
    yield
  }
}
scene S {
  far: u16[4] = [5, 6, 7, 8]
  deep2: u8[200]
  spawn A()
  every frame {
    far[n % 4] += far[(n +% 1) % 4]
    deep2[(n *% 37) % 200] +%= n +% 1
    from +%= far[n % 4] +% deep2[(n *% 37) % 200] as u16
  }
  loop { yield }
}
start S
"#,
        &ticks(12),
    );
}

/// Another actor's field: through a reference a script holds, a pool's
/// subscript, a walk's item and a single kind's name; a scene's field from
/// an actor; and an actor's own inside a walk of a pool.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_other_actors_fields() {
    must_agree(
        "computed-other",
        r"game ComputedOther { target: dmg, edition: 1 }
record R { k: u8, xs: u8[3] }
var n: u8 = 0
var kept: u16 = 0
var spare: u8 = 0
var sub: u16 = 0
var walked: u16 = 0
var lone: u16 = 0
var up: u16 = 0
var own: u16 = 0
var rows: u16 = 0
actor Cell 8x8 {
  a: u8[4] = [1, 2, 3, 4]
  r: R = R(k: 1, xs: [5, 6, 7])
  rs: R[2] = [R(k: 2, xs: [1, 1, 1]), R(k: 3, xs: [2, 2, 2])]
  loop { yield }
}
actor Boss 8x8 {
  a: u8[4] = [9, 8, 7, 6]
  loop { yield }
}
actor Eye 8x8 {
  mine: u8[4] = [2, 4, 6, 8]
  loop {
    for c in cells {
      mine[n % 4] +%= c.a[n % 4]
      own +%= mine[(n +% 1) % 4] as u16
    }
    S.board[n % 4] +%= 3
    up +%= S.board[(n +% 1) % 4] as u16 +% S.board[2] as u16
    yield
  }
}
pool cells: Cell[3]
fn first_of(r: R) -> u8 { return r.k +% r.xs[0] }
scene S {
  board: u8[4] = [1, 1, 2, 3]
  spawn Cell() in cells
  spawn Cell() in cells
  spawn Boss()
  spawn Eye()
  every frame {
    let i = n % 4
    let j = (n +% 1) % 4
    if let c = cells.first {
      c.a[i] +%= 1
      kept +%= c.a[i] as u16 +% c.a[j] as u16 +% c.a[2] as u16
      c.r.xs[n % 3] +%= c.a[j]
      kept +%= c.r.xs[n % 3] as u16 +% c.r.xs[1] as u16
      c.rs[n % 2].xs[n % 3] +%= n
      rows +%= c.rs[n % 2].xs[n % 3] as u16 +% first_of(c.rs[n % 2]) as u16
      let both = c.rs[1]
      rows +%= both.k as u16
    }
    if let c = cells[n % 2] {
      c.a[j] = c.a[i] +% n
      sub +%= c.a[j] as u16
    }
    for c in cells {
      c.a[i] +%= c.a[j]
      walked +%= c.a[i] as u16 +% c.a[1] as u16
    }
    if Boss.alive {
      Boss.a[i] = Boss.a[j] +% n
      Boss.a[j] +%= 2
      lone +%= Boss.a[i] as u16 +% Boss.a[j] as u16 +% Boss.a[1] as u16
    }
    n +%= 1
  }
  loop { yield }
}
start S
",
        &ticks(14),
    );
}

/// An index and a value that run code, in the interpreter's order, and an
/// index read from the array it indexes.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_index_and_value_order() {
    must_agree(
        "computed-order",
        r"game ComputedOrder { target: dmg, edition: 1 }
var n: u8 = 0
var t: u16 = 0
var f: u16 = 0
fn at(k: u8) -> u8 { return (k *% 3 +% 1) % 4 }
fn pick(xs: u8[4]) -> u8 { return (xs[0] +% xs[n % 4]) % 4 }
proc touch(inout x: u8[4]) -> u8 {
  x[n % 4] +%= 3
  x[(n +% 1) % 4] +%= 1
  n +%= 1
  return x[0]
}
proc next() -> u8 {
  n +%= 3
  return n
}
actor A 8x8 {
  own: u8[4] = [0, 1, 2, 3]
  loop {
    own[at(n)] = rand(0, 9)
    own[at(n)] +%= next()
    own[at(n)] = next()
    own[own[n % 4] % 4] +%= own[(n +% 1) % 4]
    own[at(own[at(n)])] +%= own[at(n +% 1)]
    own[pick(own)] +%= next()
    own[pick(own)] +%= touch(&own)
    f = f *% 31 +% own[at(n)] as u16 +% own[0] as u16 +% own[1] as u16 *% 3 +% own[2] as u16 *% 5 +% own[3] as u16 *% 7
    yield
  }
}
scene S {
  spawn A()
  every frame {
    var a: u8[4] = [4, 3, 2, 1]
    a[at(n +% 2)] = rand(0, 9)
    a[at(n)] +%= next()
    a[at(n)] = next()
    a[a[n % 4] % 4] +%= a[(n +% 1) % 4]
    a[at(a[at(n)])] +%= a[at(n +% 1)]
    a[pick(a)] +%= next()
    t = t *% 31 +% a[at(n)] as u16 +% a[0] as u16 +% a[1] as u16 *% 3 +% a[2] as u16 *% 5 +% a[3] as u16 *% 7
  }
  loop { yield }
}
start S
",
        &ticks(10),
    );
}

/// Constant stores and reads on either side of computed ones, which no pass
/// may carry a value past.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_constant_and_computed_accesses_interleave() {
    must_agree(
        "computed-forward",
        r"game ComputedForward { target: dmg, edition: 1 }
var n: u8 = 0
var seen: u16 = 0
var kept: u16 = 0
var own: u16 = 0
actor A 8x8 {
  m: u8[3] = [1, 2, 3]
  loop {
    var a: u8[3] = [4, 5, 6]
    wait 1
    a[0] = n
    kept = kept *% 31 +% a[n % 3] as u16
    a[n % 3] = 9
    kept = kept *% 31 +% a[0] as u16
    a[1] = n +% 1
    kept = kept *% 31 +% a[n % 3] as u16
    m[0] = n
    own = own *% 31 +% m[n % 3] as u16
    m[n % 3] = 9
    own = own *% 31 +% m[0] as u16
    m[1] = n +% 1
    own = own *% 31 +% m[n % 3] as u16
    n +%= 1
    yield
  }
}
scene S {
  spawn A()
  every frame {
    var a: u8[3] = [4, 5, 6]
    a[0] = n
    seen = seen *% 31 +% a[n % 3] as u16
    a[n % 3] = 9
    seen = seen *% 31 +% a[0] as u16
    if n % 2 == 0 { a[1] = n +% 1 }
    seen = seen *% 31 +% a[n % 3] as u16
    seen = seen *% 31 +% a[1] as u16
  }
  loop { yield }
}
start S
",
        &ticks(12),
    );
}

/// Locals other binders hold: a union's payload from a `var` and from a
/// `let`, an event's payload, and `let`s in handlers, a `cut`, a `race`, a
/// `finally`, a placed proc, a task and a `for` over a nested array.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_locals_of_every_binder() {
    must_agree(
        "computed-binders",
        r"game ComputedBinders { target: dmg, edition: 1 }
union U { some(xs: u8[3]), nothing }
event Sent(xs: u8[3])
event Poke
var n: u8 = 0
var u: U = .some([1, 2, 3])
var m: u16 = 0
var e: u16 = 0
var h: u16 = 0
var cu: u16 = 0
var ra: u16 = 0
var fin: u16 = 0
var placed: u16 = 0
var tasked: u16 = 0
var nest: u16 = 0
proc poke(k: u8) {
  var a: u8[3] = [k, 2, 3]
  emit Poke
  a[k % 3] +%= 1
  placed +%= a[(k +% 1) % 3] as u16 +% a[k % 3] as u16
}
task slow() {
  var a: u8[3] = [7, 8, 9]
  a[n % 3] +%= n
  wait 1
  tasked +%= a[n % 3] as u16
}
actor A 8x8 {
  loop {
    race { wait 1 } with { wait 2 } finally {
      var a: u8[3] = [3, 2, 1]
      a[n % 3] +%= n
      fin +%= a[(n +% 1) % 3] as u16 +% a[n % 3] as u16
    }
  }
}
scene S {
  spawn A()
  on Sent(xs) { e +%= xs[n % 3] as u16 }
  every 2 {
    let a: u8[4] = [n, 2, 4, 8]
    h +%= a[n % 4] as u16
  }
  every frame {
    match u {
      .some(xs) => { m +%= xs[n % 3] as u16 }
      .nothing => {}
    }
    let w = u
    match w {
      .some(xs) => { m +%= xs[(n +% 1) % 3] as u16 *% 3 }
      .nothing => {}
    }
    emit Sent([n, n +% 1, n +% 2])
    poke(n)
    let grid: u8[3][2] = [[1, 2], [3, 4], [5, n], ]
    for row in grid { nest +%= row[n % 2] as u16 }
  }
  loop {
    cut {
      var a: u8[3] = [1, n, 3]
      a[n % 3] +%= 4
      cu +%= a[(n +% 2) % 3] as u16 +% a[n % 3] as u16
    }
    race {
      var a: u8[3] = [2, n, 4]
      a[n % 3] +%= 4
      ra +%= a[(n +% 2) % 3] as u16
      wait 1
    } with { wait 3 }
    await slow()
    n +%= 1
    yield
  }
}
start S
",
        &ticks(16),
    );
}

/// A pooled actor's local replaced, killed and walked: each slot keeps its
/// own, a `finally` among them.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_pooled_locals_and_replacing_spawns() {
    must_agree(
        "computed-pooled",
        r"game ComputedPooled { target: dmg, edition: 1 }
var n: u8 = 0
var seen: u16 = 0
var ended: u16 = 0
actor Spark 8x8 {
  seed: u8 = 0
  every frame {
    var a: u8[4] = [seed, 1, 2, 3]
    a[n % 4] +%= seed
    seen = seen *% 31 +% a[n % 4] as u16 +% a[0] as u16
  }
  loop { race { wait 99 } with { wait 99 } finally {
    var z: u8[4] = [seed, 9, 8, 7]
    z[n % 4] +%= 1
    ended = ended *% 31 +% z[n % 4] as u16 +% z[0] as u16
  } }
}
pool sparks: Spark[3] recycle
scene S {
  spawn Spark(seed: 1) in sparks
  spawn Spark(seed: 2) in sparks
  every frame {
    if n % 3 == 0 { spawn Spark(seed: n +% 100) in sparks }
    n +%= 1
  }
  loop { yield }
}
start S
",
        &ticks(12),
    );
}

/// `for`, `any` and `count` over a field's array, and a walk over a local a
/// computed index also reaches.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_walks_over_fields_and_held_locals() {
    must_agree(
        "computed-walks",
        r"game ComputedWalks { target: dmg, edition: 1 }
var n: u8 = 0
var s: u16 = 0
var t: u16 = 0
var anyf: u8 = 0
actor Bag 8x8 {
  inv: u8[3] = [0, 4, 1]
  loop {
    for x in inv { s = s *% 7 +% x as u16 }
    if any(inv, it > 3) { anyf +%= 1 }
    inv[n % 3] +%= 1
    yield
  }
}
scene S {
  marks: i8[2] = [-1, 2]
  every frame {
    if all(marks, it < 0) { anyf +%= 10 }
    marks[n % 2] -%= 1
    var a: u8[4] = [n, 1, 2, 3]
    for (i, x) in a {
      a[i] = x +% 2
      t = t *% 7 +% x as u16 +% a[(n +% 1) % 4] as u16
    }
    n +%= 1
  }
  spawn Bag()
  loop { yield }
}
start S
",
        &ticks(10),
    );
}

/// A held local while a walk of a pool takes the base: declared outside
/// the walk or in its body, read by a predicate, and an element's address
/// passed `inout`, of a held local, an own field, another actor's and a
/// single kind's.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_walk_bases_and_element_addresses() {
    must_agree(
        "computed-bases",
        r"game ComputedBases { target: dmg, edition: 1 }
var n: u8 = 0
var seen: u16 = 0
actor C 8x8 {
  a: u8[4] = [1, 2, 3, 4]
  loop { yield }
}
pool ps: C[3]
actor Boss 8x8 {
  a: u8[4] = [9, 8, 7, 6]
  loop { yield }
}
actor B 8x8 {
  a: u8[4] = [5, 6, 7, 8]
  loop { yield }
}
proc swap(inout x: u8, inout y: u8) {
  let t = x
  x = y +% 1
  y = t
}
actor A 8x8 {
  own: u8[4] = [1, 3, 5, 7]
  on hit B as b {
    var h: u8[4] = [1, 1, 2, 2]
    b.a[n % 4] +%= own[n % 4] +% h[n % 4]
    seen = seen *% 31 +% b.a[(n +% 1) % 4] as u16 +% b.a[1] as u16 +% b.a[n % 4] as u16
  }
  loop {
    var t: u8[4] = [2, 4, 6, 8]
    for c in ps {
      var inner: u8[4] = [n, 1, 1, 1]
      inner[n % 4] +%= c.a[n % 4]
      t[n % 4] +%= inner[n % 4] +% own[n % 4]
      c.a[(n +% 1) % 4] +%= t[n % 4]
      seen = seen *% 31 +% inner[(n +% 1) % 4] as u16 +% t[n % 4] as u16
    }
    if any(ps, it.a[n % 4] > t[(n +% 1) % 4]) { seen +%= 1 }
    seen +%= count_of(t[n % 4])
    swap(&own[0], &t[n % 4])
    swap(&own[n % 4], &t[1])
    if let c = ps.first {
      swap(&c.a[n % 4], &t[1])
      seen = seen *% 31 +% c.a[n % 4] as u16 +% t[1] as u16
    }
    if Boss.alive {
      swap(&Boss.a[n % 4], &own[1])
      seen = seen *% 31 +% Boss.a[n % 4] as u16 +% own[1] as u16
    }
    var rs: C?[2] = [ps.first, ps[1]]
    if let c = rs[n % 2] {
      c.a[n % 4] +%= 1
      seen = seen *% 31 +% c.a[n % 4] as u16
    }
    seen = seen *% 31 +% t[n % 4] as u16 +% own[n % 4] as u16 +% t[(n +% 1) % 4] as u16 +% own[(n +% 3) % 4] as u16
    n +%= 1
    yield
  }
}
fn count_of(x: u8) -> u16 { return x as u16 +% 1 }
scene S {
  spawn C() in ps
  spawn C() in ps
  spawn Boss()
  spawn B(pos: (40, 40))
  spawn A(pos: (40, 40))
  loop { yield }
}
start S
",
        &ticks(14),
    );
}

/// One-element arrays, a large held local in a pooled kind, an actor's
/// `finally` run by another's `kill`, a handler's payload held past a wait,
/// and `self`'s field.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_one_element_large_and_finally_locals() {
    must_agree(
        "computed-sizes",
        r"game ComputedSizes { target: dmg, edition: 1 }
event E(xs: u8[3])
var n: u8 = 0
var seen: u16 = 0
var ended: u16 = 0
var one: u16 = 0
var big: u16 = 0
actor C 8x8 {
  seed: u8 = 0
  a: u8[4] = [1, 2, 3, 4]
  loop {
    self.a[n % 4] +%= 1
    race { wait 99 } with { wait 99 } finally {
      var z: u8[4] = [seed, 9, 8, 7]
      z[n % 4] +%= self.a[n % 4]
      ended = ended *% 31 +% z[n % 4] as u16 +% z[0] as u16
    }
  }
}
pool ps: C[3]
actor Wide 8x8 {
  every frame {
    var a: u8[100] = [for i in 0..100: 7]
    a[n % 100] +%= 1
    big = big *% 31 +% a[(n *% 3) % 100] as u16 +% a[n % 100] as u16 +% a[99] as u16
  }
  loop { yield }
}
pool wides: Wide[2]
scene S {
  on E(xs) {
    seen +%= xs[n % 3] as u16
    wait 1
    seen = seen *% 31 +% xs[n % 3] as u16
  }
  spawn C(seed: 3) in ps
  spawn C(seed: 5) in ps
  spawn Wide() in wides
  spawn Wide() in wides
  every frame {
    var t: u8[1] = [n]
    t[n % 1] +%= 2
    one +%= t[0] as u16 +% t[n % 1] as u16
    emit E([n, 2, 3])
    n +%= 1
  }
  wait 3
  var kept: u8[1] = [4]
  wait 1
  kept[n % 1] +%= 2
  one +%= kept[0] as u16
  for c in ps { kill c }
  loop { yield }
}
start S
",
        &ticks(12),
    );
}

/// Computed reads where the base may be another record's: a spawn's
/// arguments (into a single slot, a pool and inside a walk), a computed
/// default, an event's payload and a spawn on a replacing pool.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_computed_reads_in_spawns_and_payloads() {
    must_agree(
        "computed-spawn-args",
        r"game ComputedSpawnArgs { target: dmg, edition: 1 }
event E(x: u8, xs: u8[3])
var n: u8 = 0
var seen: u16 = 0
actor C 8x8 {
  hp: u8 = 0
  mp: u8 = 0
  loop { yield }
}
pool ps: C[3] recycle
actor Q 8x8 {
  hp: u8 = 0
  loop { yield }
}
pool qs: Q[3]
actor A 8x8 {
  own: u8[4] = [3, 5, 7, 9]
  loop {
    var t: u8[4] = [2, 4, 6, 8]
    spawn C(hp: own[n % 4], mp: t[(n +% 1) % 4]) in ps
    if let q = spawn Q(hp: t[n % 4] +% own[(n +% 2) % 4]) in qs {
      seen = seen *% 31 +% q.hp as u16
      kill q
    }
    for c in ps {
      c.mp +%= own[n % 4] +% t[n % 4]
      spawn Q(hp: own[(n +% 1) % 4] +% t[(n +% 2) % 4]) in qs
    }
    for q in qs {
      seen = seen *% 31 +% q.hp as u16
      kill q
    }
    emit E(t[n % 4], [own[n % 4], t[n % 4], 1])
    n +%= 1
    yield
  }
}
scene S {
  on E(x, xs) { seen = seen *% 31 +% x as u16 +% xs[n % 3] as u16 }
  spawn A()
  loop { yield }
}
start S
",
        &ticks(10),
    );
}

/// A held local of references, whose storage is wider reserved than laid:
/// the first pass's stand-in addresses must not survive into the ROM (they
/// did, reading the state at $C000, where no storage was placed for it).
#[test]
fn a_held_array_of_references_agrees() {
    must_agree(
        "computed-refs",
        r"game ComputedRefs { target: dmg, edition: 1 }
var n: u8 = 0
actor C 8x8 {
  hp: u8 = 1
  loop { yield }
}
pool ps: C[3]
scene S {
  spawn C() in ps
  spawn C() in ps
  every frame {
    var rs: C?[2] = [ps[0], ps[1]]
    if let c = rs[n % 2] { c.hp +%= 1 }
    n +%= 1
  }
  loop { yield }
}
start S
",
        &ticks(6),
    );
}

/// A banked game: the stores and the reads from another bank.
const BANKED: &str = r"game ComputedBanked { target: dmg, edition: 1 }
let B: u8[64] = [for i in 0..64: (i * 3) as u8]
var seen: u16 = 0
var k: u8 = 0
actor A 8x8 {
  own: u8[4] = [1, 2, 3, 4]
  loop {
    own[k % 4] +%= B[k % 64]
    seen +%= own[(k +% 1) % 4] as u16
    yield
  }
}
scene S {
  spawn A()
  every frame {
    var a: u8[8] = [8, 7, 6, 5, 4, 3, 2, 1]
    a[k % 8] +%= B[k % 64]
    seen +%= a[(k +% 3) % 8] as u16
    k +%= 5
  }
  loop { yield }
}
start S
";

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_banked_games_computed_reads() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let p = lowered("computedbanked", BANKED, true);
    let places: BTreeMap<_, _> = (0..p.scripts.len())
        .map(|s| (Unit::Script(s), Place::Bank(2)))
        .chain((0..p.routines.len()).map(|r| (Unit::Routine(r), Place::Bank(3))))
        .collect();
    let plan = BankPlan {
        scene_banks: vec![2],
        places,
        used: Vec::new(),
    };
    let asm = ldh_gb::emit_banked(&p, &plan).expect("banked assembly");
    let work = workdir("computed_reads", "banked");
    let Some(rom) = build(&bin, &work, "computedbanked", &asm) else {
        return;
    };
    agrees(&bin, &work, "computedbanked", BANKED, &p, &rom, 12);
}
