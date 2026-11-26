//! Leaf iR9IiD: a vector compound assignment, `x op= e` as `x = x op e`
//! (04 §6 ▸ Compound assignment), each component by its scalar's row:
//! `+=`, `-=`, `+%=` and `-%=` of two vectors (a `vel2` into a `v2` by the
//! `fx` with `px` row, a `Dir` as its unit `v2`), in place, and unary `-`.
//! Built through gbcli and compared with the interpreter tick by tick.
//! Not here: `*=`, `/=` and `*%=` by a scalar, each component a
//! fixed-point `*` or `/`, refused by name when this leaf landed and built
//! by leaf qwbBR9 (lang_arith.rs compares them), and `+|=`
//! and `-|=`, a signed saturation of `px` or `fx` (refused at emit, as a
//! scalar one is).

use crate::rv114_probes::{must_agree, ticks};

/// The scroller's Lift step `pos += vel`, and every operator on an own
/// field, a `var` and a scene field.
const OWN: &str = r#"game VecOwn { target: dmg, edition: 1 }
var g: v2 = (5, 6)
var w: vel2 = (1.5, -0.25)
actor Lift 8x8 {
  vel: vel2 = (0.5, -0.5)
  home: v2 = (10, 200)
  spin: vel2 = (2.0, 3.0)
  d: Dir
  every frame {
    pos += vel
    home -= vel
    home += (1, -2)
    home -= d
    home +%= (300, 1)
    home -%= (2, 300)
    spin += vel
    spin -= (0.25, 0.25)
    vel = -vel
  }
}
pool lifts: Lift[2]
scene S {
  spawn Lift(pos: (40, 50)) in lifts
  spawn Lift(pos: (60, 70), vel: (0.25, 1.0)) in lifts
  loop {
    g += w
    g -= (1, 1)
    yield
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_vector_compound_assignment_agrees_with_the_interpreter() {
    must_agree("vec-own", OWN, &ticks(10));
}

/// The scroller's ride, `h.pos += l2.vel`: through an actor parameter of
/// a `proc`, the right side another actor's field through an `if let`
/// reference, and an `on hit` binder's field.
const RIDE: &str = r#"game VecRide { target: dmg, edition: 1 }
var rides: u8 = 0
actor Lift 8x8 {
  vel: vel2 = (0.5, -0.25)
  every frame { pos += vel }
}
pool lifts: Lift[2]
fn first_lift() -> Lift? {
  for l in lifts { return l }
  return none
}
proc ride(h: Hero) {
  let l = first_lift()
  if let l2 = l {
    h.pos += l2.vel
    rides += 1
  }
}
actor Hero 8x8 {
  push: vel2 = (0.0, 0.0)
  every frame { ride(self) }
  on hit Lift as other {
    push += other.vel
    other.pos -= push
  }
}
scene S {
  spawn Lift(pos: (40, 50)) in lifts
  spawn Hero(pos: (40, 50))
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_ride_through_references_agrees_with_the_interpreter() {
    must_agree("vec-ride", RIDE, &ticks(12));
}

/// A single actor reading its own vectors through its kind's name while
/// it writes them, a component at a time: its own field is a place from
/// its base, the named one an absolute place, the same bytes (review
/// rv148 F1's rule, ldh-lower alias.rs). A swap, an in-place sum and a
/// whole copy.
const SINGLE_SELF: &str = r#"game VecSingle { target: dmg, edition: 1 }
actor Hero 8x8 {
  home: v2 = (3, 4)
  every frame {
    pos = (Hero.pos.y, Hero.pos.x)
    home += (1, Hero.home.x)
    home = Hero.home
  }
}
scene S {
  spawn Hero(pos: (10, 20))
  loop { yield }
}
start S
"#;

#[test]
fn a_single_actor_reading_its_own_vector_through_its_name_agrees() {
    must_agree("vec-single-self", SINGLE_SELF, &ticks(4));
}
