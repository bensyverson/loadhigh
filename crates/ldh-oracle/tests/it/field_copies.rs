//! Leaf JVsMuE: a whole array that is a field (`m.own`, `self.own`,
//! `r.xs`), copied. Only an array named whole or below an index had
//! leaves; a field's was read as one scalar and refused by name.

use crate::rv114_probes::{must_agree, ticks};

/// Another actor's array field through a reference, a single kind's, a
/// pool walk's item's and the actor's own: each copy keeps the values it
/// was taken with while the field is written, and a walk over one that its
/// body writes sees the values at its entry.
#[test]
fn a_whole_array_field_of_an_actor_is_copied() {
    must_agree(
        "field-copies",
        r"game FieldCopies { target: dmg, edition: 1 }
var w: u16 = 0
var seen: u16 = 0
var n: u8 = 0
var kept: u8[4]
actor C 8x8 {
  own: u8[4] = [1, 2, 3, 4]
  loop {
    let mine = self.own
    self.own[n % 4] +%= 1
    w = w *% 31 +% mine[n % 4] as u16 +% self.own[n % 4] as u16
    yield
  }
}
actor Boss 8x8 {
  wide: u16[3] = [500, 600, 700]
  loop { yield }
}
pool ps: C[3]
scene S {
  spawn C() in ps
  spawn Boss()
  yield
  every frame {
    if let m = ps.first {
      let c = m.own
      m.own[0] +%= 9
      kept = m.own
      m.own[3] +%= 2
      seen = seen *% 31 +% c[0] as u16 +% c[3] as u16 +% kept[0] as u16 +% kept[3] as u16
      for x in m.own {
        m.own[2] +%= 1
        seen = seen *% 31 +% x as u16
      }
    }
    for p in ps {
      let c = p.own
      p.own[n % 4] +%= 3
      seen = seen *% 31 +% c[n % 4] as u16
    }
    if Boss.alive {
      let b = Boss.wide
      Boss.wide[1] +%= 1
      seen = seen *% 31 +% b[1] +% b[n % 3]
      for x in Boss.wide {
        Boss.wide[(n +% 1) % 3] +%= x
        seen +%= x
      }
    }
    n +%= 1
  }
  loop { yield }
}
start S
",
        &ticks(10),
    );
}

/// The places a value also goes: a task's argument while the field is
/// written across its wait, a nested array's row and a constant's field as
/// arguments, a `fn`'s result bound by `let`, a ring's item, a union's
/// payload, a nested literal, and the owner's own field inside a walk of its
/// pool.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_field_arrays_in_calls_returns_rings_and_unions() {
    must_agree(
        "field-calls",
        r"game FieldCalls { target: dmg, edition: 1 }
record R { xs: u8[3] = [1, 2, 3] }
union U { some(xs: u8[3]), nothing }
let K: R = R(xs: [11, 12, 13])
var n: u8 = 0
var w: u16 = 0
var u: U = .nothing
var pair: u8[2][3]
var late: u8[3]
actor C 8x8 {
  own: u8[3] = [4, 5, 6]
  g: u8[2][3] = [[1, 2, 3], [7, 8, 9]]
  loop {
    for p in cs {
      let mine = self.own
      p.own[n % 3] +%= mine[(n +% 1) % 3]
      w = w *% 31 +% mine[n % 3] as u16
    }
    yield
  }
}
pool cs: C[2]
fn sum(xs: u8[3]) -> u16 { return xs[0] as u16 +% xs[1] as u16 *% 3 +% xs[2] as u16 *% 5 }
fn of(c: C) -> u8[3] { return c.own }
fn row(c: C, i: u8) -> u8[3] { return c.g[i % 2] }
task later(xs: u8[3]) {
  wait 2
  late = xs
}
scene S {
  q: ring<u8[3], 4>
  spawn C() in cs
  spawn C() in cs
  yield
  loop {
    if let a = cs[0] {
      let i = n % 2
      race {
        await later(a.own)
      } with {
        a.own[1] +%= 10
        wait 3
      }
      w = w *% 31 +% sum(late)
      w = w *% 31 +% sum(a.g[0]) +% sum(a.g[i]) +% sum(K.xs)
      let r = of(a)
      let t = row(a, n)
      a.own[0] +%= 1
      a.g[1][2] +%= 1
      w = w *% 31 +% sum(r) +% sum(t)
      pair = [a.own, a.g[1]]
      u = .some(a.own)
      q.push(a.own)
      a.own[2] +%= 3
      match u {
        .some(xs) => { w = w *% 31 +% sum(xs) }
        .nothing => {}
      }
      w = w *% 31 +% sum(pair[0]) +% sum(pair[i])
    }
    n +%= 1
    yield
  }
}
start S
",
        &ticks(24),
    );
}

/// An `on hit` binder's array field, and a walk over a field's array whose
/// body waits while another trail writes it.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_field_arrays_of_a_binder_and_across_waits() {
    must_agree(
        "field-binder",
        r"game FieldBinder { target: dmg, edition: 1 }
var n: u8 = 0
var w: u16 = 0
var t: u16 = 0
actor B 8x8 {
  own: u8[3] = [4, 5, 6]
  loop { self.own[n % 3] +%= 1
    yield }
}
actor A 8x8 {
  on hit B as b {
    let c = b.own
    b.own[0] +%= 3
    w = w *% 31 +% c[0] as u16 +% b.own[0] as u16
    for x in b.own {
      b.own[1] +%= 1
      w = w *% 31 +% x as u16
    }
  }
  loop { yield }
}
scene S {
  marks: u8[3] = [1, 2, 3]
  spawn B(pos: (40, 40))
  spawn A(pos: (40, 40))
  every frame { marks[n % 3] +%= 5
    n +%= 1 }
  loop {
    for x in marks {
      wait 2
      t = t *% 31 +% x as u16 +% marks[1] as u16
    }
    if B.alive {
      for x in B.own {
        wait 1
        t = t *% 31 +% x as u16
      }
      let kept = B.own
      wait 2
      t = t *% 31 +% kept[0] as u16 +% kept[2] as u16
    }
  }
}
start S
",
        &ticks(30),
    );
}

/// Every element type, and a record's array field (a `var`'s, a scene
/// field's, an actor's record's), each into a new local, a local kept
/// across a wait, a `var`, another actor's field, a call's argument and
/// result, a record built of it, a payload and a spawn's argument.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_field_arrays_wherever_a_value_goes() {
    must_agree(
        "field-wherever",
        r"game FieldWherever { target: dmg, edition: 1 }
record P { k: u8 = 1, v: u16 = 2 }
record R { tag: u8 = 7, xs: u8[3] = [1, 2, 3] }
event E(xs: u8[3])
var n: u8 = 0
var w: u16 = 0
var r: R = R()
var out: u8[3]
var outs: P[2]
var grid: u8[2][2]
var built: R = R()
actor C 8x8 {
  own: u8[3] = [4, 5, 6]
  ps: P[2] = [P(k: 3, v: 4), P(k: 5, v: 6)]
  g: u8[2][2] = [[1, 2], [3, 4]]
  rec: R = R(xs: [9, 8, 7])
  signed: i16[2] = [-4, 300]
  lit: bool[2] = [true, false]
  at: v2[2] = [(1, 2), (3, 4)]
  loop { yield }
}
pool cs: C[2]
actor D 8x8 {
  given: u8[3] = [0, 0, 0]
  loop {
    w = w *% 31 +% given[0] as u16 +% given[2] as u16
    yield
    kill self
  }
}
pool ds: D[3]
fn sum(xs: u8[3]) -> u16 { return xs[0] as u16 +% xs[1] as u16 *% 3 +% xs[2] as u16 *% 5 }
proc touch(c: C) {
  let a = c.own
  c.own[0] +%= 1
  w = w *% 31 +% a[0] as u16 +% c.own[0] as u16
}
scene S {
  hoard: R = R(xs: [30, 31, 32])
  on E(xs) { w = w *% 31 +% sum(xs) }
  spawn C() in cs
  spawn C() in cs
  yield
  loop {
    if let a = cs[0] {
      if let b = cs[1] {
        a.own = b.own
        b.own[n % 3] +%= 7
        out = a.own
        outs = a.ps
        a.ps[1].v +%= 100
        grid = a.g
        a.g[1][0] +%= 3
        let s = a.signed
        let f = a.lit
        let at = a.at
        let inner = a.rec.xs
        a.rec.xs[0] +%= 1
        a.signed[0] -%= 1
        a.lit[1] = !a.lit[1]
        a.at[0] += (1, 1)
        w = w *% 31 +% (s[0] +% s[1]) as u16 +% inner[0] as u16 +% at[0].x as u16
        if f[1] { w +%= 11 }
        w = w *% 31 +% sum(a.own) +% sum(a.rec.xs) +% sum(r.xs) +% sum(hoard.xs)
        built = R(tag: n, xs: b.own)
        emit E(a.own)
        spawn D(given: b.own) in ds
        touch(b)
      }
    }
    let mine = r.xs
    let theirs = hoard.xs
    r.xs[0] +%= 1
    hoard.xs[1] +%= 2
    let c = built.xs
    wait 1
    w = w *% 31 +% mine[0] as u16 +% theirs[1] as u16 +% c[n % 3] as u16
    for x in r.xs { r.xs[(n +% 1) % 3] +%= x }
    for p in cs {
      for x in p.own {
        p.own[1] +%= x
        w +%= x as u16
      }
    }
    w = w *% 31 +% out[0] as u16 +% outs[1].v +% grid[1][0] as u16 +% built.xs[2] as u16
    n +%= 1
    yield
  }
}
start S
",
        &ticks(20),
    );
}
