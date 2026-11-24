//! `bag.reseed(n)` on the cartridge (04 ▸ 6, `rand` streams, Revision
//! 1554; leaf eVV8I2): the stream's word takes `n`, so its draws after it
//! are a stream seeded `n`'s, tick for tick with the interpreter, whose
//! trace carries each stream's state (`rng.<name>`). Names carry the
//! `rsd-` prefix: must_agree's work folder is shared by name.

use crate::rv114_probes::{must_agree, ticks};

/// A literal, a `var` and a computed seed, in a scene and in a proc,
/// beside the default stream and a second named one the reseed leaves
/// alone.
#[test]
fn a_reseed_agrees_with_the_interpreter() {
    must_agree(
        "rsd-agree",
        r"game RsdAgree { target: dmg, edition: 1 }
rng bag seeded 7
rng dice seeded 300
var seed: u16 = 4000
var a: u8 = 0
var b: u8 = 0
var c: u8 = 0
proc again(s: u16) {
  bag.reseed(s)
  a = bag.rand(0, 255)
}
scene S {
  every frame {
    a = bag.rand(0, 255)
    b = rand(0, 255)
    c = dice.rand(0, 9)
  }
  loop {
    wait 3
    bag.reseed(seed)
    seed = seed *% 3 +% 1
    wait 2
    bag.reseed(65535)
    again(seed +% 1)
  }
}
start S
",
        &ticks(40),
    );
}
