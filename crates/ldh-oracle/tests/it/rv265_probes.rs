//! Review rv265's probes of `bag.reseed(n)` on the cartridge (commit
//! 634102f1): the interpreter and the ROM must agree on every reseed
//! program the checker accepts. Names carry the `rv265-` prefix: the work
//! folder is shared by name.

use crate::rv114_probes::{agrees_or_is_refused, must_agree, ticks};

/// Two streams declared out of name order (ids are by sorted name), the
/// later-declared one reseeded: the reseed must reach the same word on
/// both executors.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv265_reseed_streams_out_of_name_order() {
    must_agree(
        "rv265-order",
        r"game Rv265Order { target: dmg, edition: 1 }
rng zeta seeded 9
rng alpha seeded 5
var a: u8 = 0
var z: u8 = 0
scene S {
  every frame {
    a = alpha.rand(0, 255)
    z = zeta.rand(0, 255)
  }
  loop {
    wait 2
    zeta.reseed(1234)
    wait 3
    alpha.reseed(65535)
  }
}
start S
",
        &ticks(20),
    );
}

/// A task that reseeds from a scene field, a cast and a wrapping
/// computation, twice in one tick, with the edge seeds 1 and 65535.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv265_reseed_in_a_task_twice_a_tick() {
    must_agree(
        "rv265-task",
        r"game Rv265Task { target: dmg, edition: 1 }
rng bag seeded 7
var a: u8 = 0
var b: u8 = 0
var k: u8 = 3
task mix(s: u16) -> u8 {
  bag.reseed(s)
  let x = bag.rand(0, 255)
  bag.reseed(s +% 17)
  wait 1
  bag.reseed(1)
  let y = bag.rand(0, 255)
  return x +% y
}
scene S {
  seedf: u16 = 65535
  every frame { b = bag.rand(0, 255) }
  loop {
    a = await mix(seedf)
    seedf = seedf -% 3
    a = await mix(k as u16 * 1000)
    k += 1
  }
}
start S
",
        &ticks(24),
    );
}

/// A reseed in each branch of a `par` in one tick, and in its `finally`.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv265_reseed_in_par_branches() {
    must_agree(
        "rv265-par",
        r"game Rv265Par { target: dmg, edition: 1 }
rng bag seeded 7
var a: u8 = 0
var b: u8 = 0
var f: u8 = 0
var n: u16 = 50
task both() {
  par {
    bag.reseed(n)
    a = bag.rand(0, 255)
    wait 2
    a = bag.rand(0, 255)
  } with {
    bag.reseed(n +% 1)
    b = bag.rand(0, 255)
    wait 1
    bag.reseed(900)
    b = bag.rand(0, 255)
  } finally {
    bag.reseed(n *% 7)
    f = bag.rand(0, 255)
  }
}
scene S {
  loop {
    await both()
    n += 3
    yield
  }
}
start S
",
        &ticks(20),
    );
}

/// A reseed in a cut's body and right after it, from an actor's field.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv265_reseed_in_a_cut_and_an_actor() {
    must_agree(
        "rv265-cut",
        r"game Rv265Cut { target: dmg, edition: 1 }
rng bag seeded 7
var a: u8 = 0
var c: u8 = 0
actor A 8x8 {
  hp: u16 = 4242
  wait 2
  cut fade 2 {
    bag.reseed(hp)
    a = bag.rand(0, 255)
  }
  bag.reseed(hp +% 1)
  a = bag.rand(0, 255)
  loop {
    yield
    hp = hp +% 9
    bag.reseed(hp)
  }
}
scene S {
  spawn A
  every frame { c = bag.rand(0, 255) }
  loop { yield }
}
start S
",
        &ticks(24),
    );
}

/// A reseed in a `when` handler and an `on press` handler.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv265_reseed_in_handlers() {
    let input =
        r#"{"ticks": 24, "keys": [[5, ["a"]], [6, []], [11, ["a"]], [12, []]], "pokes": []}"#;
    must_agree(
        "rv265-when",
        r"game Rv265When { target: dmg, edition: 1 }
rng bag seeded 7
var a: u8 = 0
var t: u8 = 0
scene S {
  every frame { t += 1 }
  when t % 4 == 0 {
    bag.reseed(t as u16 + 1)
  }
  on press a {
    bag.reseed(31337)
  }
  every frame { a = bag.rand(0, 255) }
  loop { yield }
}
start S
",
        input,
    );
}

/// F3 on the cartridge: scene A names `pad` only as a built-in's canvas
/// argument; scene B's map legend-spawns K with `pad`'s handle in its
/// field, and K draws through it. handles.rs walks no asset, so `pad`
/// stays A's own and shares the union with B's `mine` on the ROM, as in
/// rv264 F1. Today the lowering refuses a legend spawn's non-constant
/// argument, so this passes as refused; once it lowers one, it must
/// agree.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv265_f3_a_handle_passed_by_a_legend_spawn() {
    agrees_or_is_refused(
        "rv265-legend",
        "game G { target: dmg, edition: 1 }
tiles ts (empty)
canvas pad 16x16
canvas mine 16x16
var k: u8 = 9
var j: u8 = 9
actor K 8x8 {
  c: canvas = mine
  k = ink_at(c, 0, 0)
  fill(c, 2)
  loop { yield }
}
map lvl cell 8 legend { '.': empty, 'k': empty spawn K(c: pad) } \"\"\"
.k
\"\"\"
scene A {
  plot(pad, 0, 0, 3)
  wait 1
  goto B
}
scene B {
  map lvl
  wait 1
  j = ink_at(mine, 5, 5)
  loop { yield }
}
start A
",
        &ticks(8),
        "legend spawn's argument that is not a constant",
    );
}

/// A reseed, then a `goto`: the stream is program state, kept across the
/// scene start, and a reseed in the new scene's first tick.
#[test]
fn rv265_reseed_across_a_goto() {
    must_agree(
        "rv265-goto",
        r"game Rv265Goto { target: dmg, edition: 1 }
rng bag seeded 7
var a: u8 = 0
var b: u8 = 0
scene A {
  bag.reseed(777)
  wait 2
  goto B
}
scene B {
  a = bag.rand(0, 255)
  bag.reseed(a as u16 + 1)
  every frame { b = bag.rand(0, 255) }
  loop { yield }
}
start A
",
        &ticks(12),
    );
}
