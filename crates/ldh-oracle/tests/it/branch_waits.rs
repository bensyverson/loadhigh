//! Leaf uGi0hI: a wait ends every temporary on its own path only. A local
//! held in temporaries and read in a sibling of the branch that waits was
//! refused by the build: an `if`'s `else`, and a later branch of a `race`
//! or `par`, which first runs at its own record's turn, so its locals are
//! its owner's storage (trail_frames.rs).

use crate::rv114_probes::{must_agree, ticks};

/// The `then` waits and the `else` reads: an array (at a constant and a
/// computed index), a record, a vector and scalars. The `else` binds more
/// locals of its own, which must not take the temporaries of those it
/// still reads.
#[test]
fn a_wait_in_one_branch_leaves_the_siblings_locals() {
    must_agree(
        "branch-waits",
        r"game BranchWaits { target: dmg, edition: 1 }
record R { a: u8 = 1, b: u16 = 2 }
var n: u8 = 0
var w: u16 = 0
var mid: u16 = 0
scene S {
  loop {
    var a: u8[4] = [n, 2, 3, 4]
    var r: R = R(a: n +% 5, b: 700)
    let v: v2 = (3, 4)
    let x: u8 = n +% 9
    let y: u16 = n as u16 *% 300
    if n % 2 == 0 {
      let z: u16 = 65000
      wait 2
      mid +%= 1
    } else {
      let p: u16 = n as u16 +% 12345
      let q: u16 = p *% 3
      a[n % 4] +%= 5
      r.b +%= q
      w = w *% 31 +% a[3] as u16 +% a[n % 4] as u16 +% r.b +% r.a as u16
      w = w *% 31 +% x as u16 +% y +% p +% v.x as u16 +% v.y as u16
    }
    n +%= 1
    yield
  }
}
start S
",
        &ticks(14),
    );
}

/// The sibling shapes of `if`: an `else if` chain over an awaited task and
/// a waiting `for`, no `else`, an `if let` whose binder the other branch
/// reads, a `then` that leaves after its wait, and a `match` arm.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_every_shape_of_branch_that_waits() {
    must_agree(
        "branch-shapes",
        r"game BranchShapes { target: dmg, edition: 1 }
union U { one(k: u8), two }
var n: u8 = 0
var w: u16 = 0
var left: u16 = 0
actor C 8x8 {
  hp: u8 = 7
  loop { yield }
}
pool ps: C[2]
task pause() { wait 1 }
scene S {
  spawn C() in ps
  loop {
    var a: u8[3] = [n, 2, 3]
    let x: u16 = n as u16 *% 1000 +% 5
    if n % 4 == 0 {
      await pause()
    } else if n % 4 == 1 {
      for i in 0..2 { wait 1 }
    } else if n % 4 == 2 {
      if x > 3000 {
        wait 1
      } else {
        w = w *% 31 +% x +% a[n % 3] as u16
      }
    } else {
      a[n % 3] +%= 7
      w = w *% 31 +% x +% a[0] as u16 +% a[n % 3] as u16
    }
    var b: u8[2] = [n, 9]
    if let c = ps.first {
      if n % 3 == 0 {
        wait 1
      } else {
        w = w *% 31 +% c.hp as u16 +% b[n % 2] as u16
        c.hp +%= 1
      }
    }
    let k: u8 = n +% 40
    var t: u8[2] = [k, 1]
    for i in 0..4 {
      if n % 5 == 0 {
        wait 1
        left +%= 500
        break
      } else {
        left +%= k as u16 +% t[i % 2] as u16 +% 400
      }
    }
    var u: U = .two
    if n % 3 == 0 { u = .one(n) }
    let m: u16 = n as u16 +% 77
    match u {
      .one(j) => { wait j % 2 + 1 }
      .two => { w = w *% 31 +% m }
    }
    n +%= 1
    yield
  }
}
start S
",
        &ticks(48),
    );
}

/// The same in a pooled actor's script and a handler, and with an `else`
/// that waits after the `then` read its local.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_branch_waits_in_actors_and_handlers() {
    must_agree(
        "branch-actors",
        r"game BranchActors { target: dmg, edition: 1 }
event Ping(k: u8)
var n: u8 = 0
var w: u16 = 0
var h: u16 = 0
var e: u16 = 0
actor A 8x8 {
  id: u8 = 0
  m: u8 = 0
  loop {
    var a: u8[3] = [id, m, 3]
    let x: u8 = id +% m
    if (id +% m) % 2 == 0 {
      wait 1
    } else {
      a[m % 3] +%= 2
      w = w *% 31 +% a[m % 3] as u16 +% a[2] as u16 +% x as u16
    }
    if m % 3 == 0 {
      w = w *% 31 +% x as u16
    } else {
      wait 2
    }
    m +%= 1
    yield
  }
}
pool as_: A[3]
scene S {
  on Ping(k) {
    let y: u16 = k as u16 *% 513
    var b: u8[2] = [k, 4]
    if k % 2 == 0 {
      wait 1
      e +%= 1
    } else {
      h = h *% 31 +% y +% b[k % 2] as u16
    }
  }
  spawn A(id: 1) in as_
  spawn A(id: 2) in as_
  loop {
    emit Ping(n)
    n +%= 1
    yield
  }
}
start S
",
        &ticks(24),
    );
}

/// An `on hit` binder, a walk's item and locals bound in the walk, each
/// read beside a branch that waits, and a spawn's `else` and a `guard`
/// that wait before code that reads on.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_branch_waits_beside_binders_and_walks() {
    must_agree(
        "branch-binders",
        r"game BranchBinders { target: dmg, edition: 1 }
var n: u8 = 0
var w: u16 = 0
actor B 8x8 {
  hp: u8 = 9
  loop { yield }
}
actor C 8x8 {
  hp: u8 = 3
  loop { yield }
}
pool ps: C[3]
actor A 8x8 {
  on hit B as b {
    if n % 3 == 0 {
      wait 1
    } else {
      w = w *% 31 +% b.hp as u16
      b.hp +%= 1
    }
  }
  loop { yield }
}
scene S {
  spawn B(pos: (40, 40))
  spawn A(pos: (40, 40))
  spawn C(hp: 4) in ps
  spawn C(hp: 8) in ps
  loop {
    for c in ps {
      var a: u8[3] = [c.hp, n, 3]
      if (c.hp +% n) % 3 == 0 {
        wait 1
      } else {
        a[n % 3] +%= c.hp
        w = w *% 31 +% a[0] as u16 +% a[n % 3] as u16
        c.hp +%= 1
      }
    }
    let x: u16 = n as u16 *% 600
    let k: u8 = n +% 2
    spawn C() in ps else {
      wait 2
      w +%= 1
    }
    w = w *% 31 +% x +% k as u16
    guard let c = ps[2] else {
      wait 1
      continue
    }
    w = w *% 31 +% c.hp as u16 +% x
    n +%= 1
    yield
  }
}
start S
",
        &ticks(40),
    );
}

/// A later branch of a `race` or `par` reads locals from before it, the
/// first branch having waited and written one of them.
#[test]
fn a_later_race_branch_reads_the_locals_before_it() {
    must_agree(
        "branch-race",
        r"game BranchRace { target: dmg, edition: 1 }
var n: u8 = 0
var w: u16 = 0
var p: u16 = 0
actor A 8x8 {
  m: u8 = 0
  loop {
    let x: u8 = m +% 3
    var a: u8[3] = [m, 2, 3]
    race {
      let spare: u16 = 60000
      wait 2
      p +%= spare
    } with {
      a[m % 3] +%= x
      p = p *% 31 +% a[m % 3] as u16 +% x as u16
      wait 3
    }
    m +%= 1
    yield
  }
}
scene S {
  spawn A()
  loop {
    let x: u16 = n as u16 *% 700
    var seen: u8 = n
    race {
      seen +%= 100
      wait 2
    } with {
      w = w *% 31 +% x +% seen as u16
      wait 1
    }
    par {
      seen +%= 1
      wait 1
      seen +%= 1
    } with {
      w = w *% 31 +% x +% seen as u16
      wait 2
      w = w *% 31 +% seen as u16
    }
    n +%= 1
    yield
  }
}
start S
",
        &ticks(30),
    );
}
