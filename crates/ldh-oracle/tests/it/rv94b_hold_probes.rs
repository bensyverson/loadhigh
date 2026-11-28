//! Review rv94b-hold of step 4.6a (a second pointer held in `DE` within a
//! call-free region, ldh-gb track/region.rs, hold.rs, sweep.rs): shapes
//! the module's smoke (gb_hold.rs) does not reach, each checked to plant
//! at least one region and then compared with the interpreter on the ROM.
//!
//! - a pool walk (F1, `DE` the item) beside two `inout` pointers, the
//!   region ending before each read of the item;
//! - an actor script's walk reading `self` through `saved_hl`, calling a
//!   routine that copies between two pointers across `if`/`else` (the
//!   region is in the routine's section, not beside the `pop hl` / `push
//!   hl`, which track_hold.rs's text case covers);
//! - records that cross a page, stepped far both ways with the carry.
//!
//! Two `inout` parameters naming one record do not check (D-EXCLUSIVITY),
//! so the pointees of `DE` and `HL` never alias.

use crate::built_roms::lowered;
use crate::rv114_probes::{must_agree, ticks};
use ldh_gb::TrackSwitches as Switches;

const ON: Switches = Switches {
    hold_de: true,
    ..Switches::DEFAULT
};

/// How many regions the switch planted in `source`'s compiled code.
fn planted(name: &str, source: &str) -> usize {
    let asm = ldh_gb::track_with(ON, || lowered(name, source).expect("emits").1);
    asm.matches("\tpush de\n\tld d, h\n\tld e, l\n").count()
}

const WALK: &str = r"game HoldWalk { target: dmg, edition: 1 }
record Rec { a: u8 = 1, b: u8 = 2, c: u8 = 3, d: u8 = 4, e: u8 = 5 }
actor Shot 8x8 {
  hp: u8 = 1
  kick: u8 = 2
}
pool shots: Shot[3]
var ps: Rec[3]
var qs: Rec[3]
var t: u8 = 0
var sum: u8 = 0
proc tally(inout p: Rec, inout q: Rec, xs: pool Shot) {
  p.a = q.b
  p.c = q.d
  p.e = q.a
  for s in xs {
    p.a = q.b +% s.hp
    q.c = p.d
    p.b = q.e
    s.kick = p.a +% q.c
    q.d = p.e
    p.e = q.a
  }
  q.c = p.a
  p.d = q.b
  q.e = p.c
}
scene S {
  every frame {
    tally(&ps[t % 3], &qs[(t + 1) % 3], shots)
    sum = sum +% ps[t % 3].a +% qs[t % 3].c +% ps[(t + 2) % 3].e
    t += 1
  }
  spawn Shot(pos: (8, 8)) in shots
  spawn Shot(pos: (16, 8)) in shots
  loop { yield }
}
start S
";

const SAVED: &str = r"game HoldSaved { target: dmg, edition: 1 }
record Rec { a: u8 = 1, b: u8 = 2, c: u8 = 3, d: u8 = 4, e: u8 = 5 }
actor Shot 8x8 {
  hp: u8 = 1
  kick: u8 = 2
}
actor Ship 8x8 {
  hp: u8 = 3
  gain: u8 = 1
  every frame {
    for s in shots {
      s.kick = self.hp +% s.hp
      mix(&ps[s.hp % 3], &qs[self.gain % 3], self.hp)
      self.gain = self.gain +% s.kick
    }
    self.hp = self.hp +% 1
  }
}
pool shots: Shot[3]
pool ships: Ship[1]
var ps: Rec[3]
var qs: Rec[3]
var t: u8 = 0
var sum: u8 = 0
proc mix(inout p: Rec, inout q: Rec, k: u8) {
  p.a = q.b
  p.c = q.d +% k
  p.e = q.a
  if k > 4 {
    q.b = p.e
    p.d = q.c
  } else {
    q.e = p.b
    p.b = q.a +% p.c
  }
  q.a = p.d
}
scene S {
  every frame {
    sum = sum +% ps[t % 3].a +% qs[t % 3].c +% ps[(t + 2) % 3].e
    t += 1
  }
  spawn Shot(pos: (8, 8)) in shots
  spawn Shot(pos: (16, 8)) in shots
  spawn Ship(pos: (24, 8)) in ships
  loop { yield }
}
start S
";

/// 41-byte records in arrays of 13, so many elements straddle a page;
/// fields 0 to 40 apart, so `DE` steps far both ways.
const CROSS: &str = r"game HoldCross { target: dmg, edition: 1 }
record Big { a: u8 = 1, w: i16 = 300, pad: u8[30], m: u8 = 9, n: u8 = 8, tail: u8[3], z: u8 = 7 }
var bigs: Big[13]
var lows: Big[13]
var t: u8 = 0
var sum: u8 = 0
proc cross(inout p: Big, inout q: Big, k: u8) {
  q.a = p.z
  q.z = p.a
  q.m = p.pad[29]
  q.n = p.pad[1]
  q.pad[0] = p.m
  q.tail[2] = p.n
  q.w = p.w +% q.w
  if k > 6 {
    q.pad[28] = p.tail[0]
    q.a = p.pad[2]
  } else {
    q.pad[3] = p.z
    q.z = p.a +% k
  }
  q.m = p.tail[1]
  q.n = p.a
  for j in 0..3 {
    q.pad[j] = p.pad[j + 26] +% k
    p.tail[j] = q.z
  }
  q.pad[27] = p.pad[4]
}
scene S {
  every frame {
    cross(&bigs[t % 13], &lows[(t + 5) % 13], t % 11)
    cross(&lows[(t + 2) % 13], &bigs[(t + 7) % 13], t % 7)
    bigs[t % 13].pad[t % 30] = t
    sum = sum +% lows[t % 13].z +% bigs[(t + 1) % 13].m +% lows[(t + 3) % 13].pad[28]
    t += 1
  }
  loop { yield }
}
start S
";

#[test]
#[ignore = "pre-release: review rv94b-hold probe, no finding"]
fn prerelease_a_pool_walk_beside_two_pointers_agrees() {
    assert!(planted("rv94b-walk", WALK) > 0);
    ldh_gb::track_with(ON, || must_agree("rv94b-walk", WALK, &ticks(30)));
}

#[test]
#[ignore = "pre-release: review rv94b-hold probe, no finding"]
fn prerelease_a_saved_owner_beside_a_held_pointer_agrees() {
    assert!(planted("rv94b-saved", SAVED) > 0);
    ldh_gb::track_with(ON, || must_agree("rv94b-saved", SAVED, &ticks(30)));
}

#[test]
#[ignore = "pre-release: review rv94b-hold probe, no finding"]
fn prerelease_records_across_a_page_stepped_far_agree() {
    assert!(planted("rv94b-cross", CROSS) > 0);
    ldh_gb::track_with(ON, || must_agree("rv94b-cross", CROSS, &ticks(40)));
}

// Step 4.6b (bytes and temporaries held in `B` and `C`, track/bytes.rs).

/// Frame bytes reloaded across `if` joins, beside an `emit` (save_temps'
/// `push bc`), `rand` with computed bounds (B and C for Range), a spawn
/// whose slot sits in BC across a fresh label while its arguments load,
/// and compares that keep the right side in C.
const BYTES: &str = r"game HoldBytes { target: dmg, edition: 1 }
var t: u8 = 0
var a: u8 = 3
var b: u8 = 9
var w: i16 = 500
var hits: u8 = 0
var made: u8 = 0
var sum: u8 = 0
var r: u8 = 0
actor K 8x8 {
  hp: u8 = 1
  dx: u8 = 2
  loop {
    hp = hp +% dx
    yield
  }
}
pool ks: K[3]
proc note(x: u8) -> u8 {
  emit ping
  return x +% hits
}
proc step(k: u8) {
  if a > b {
    sum = sum +% a
  } else {
    sum = sum +% b +% a
  }
  if a == k {
    b = b +% a
  }
  w = w +% (a as i16) - (b as i16)
  let n = note(b +% a)
  a = a +% n +% b
  r = rand(a % 8, (a % 8) + b % 16 + 1)
  if r > a {
    spawn K(hp: a, dx: b) in ks
    made = made +% a +% b
  }
  sum = sum +% a +% b +% r
}
scene S {
  on ping {
    hits = hits +% a +% b
  }
  every frame {
    step(t)
    t += 1
    if t % 5 == 0 {
      for k in ks {
        kill k
      }
    }
  }
  loop { yield }
}
start S
";

/// `ld a, b` or `ld a, c` followed at once by another write of `A` that
/// does not read it: a served reload nothing reads.
fn dead_reg_loads(asm: &str) -> usize {
    let lines: Vec<&str> = asm.lines().map(str::trim).collect();
    lines
        .windows(2)
        .filter(|w| {
            matches!(w[0], "ld a, b" | "ld a, c")
                && (w[1].starts_with("ldh a, ")
                    || w[1] == "xor a"
                    || (w[1].starts_with("ld a, ") && !w[1].starts_with("ld a, a")))
        })
        .count()
}

#[test]
#[ignore = "pre-release: review rv94b-hold probe, no finding"]
fn prerelease_bytes_held_beside_emits_spawns_and_rand_agree() {
    let asm = ldh_gb::track_with(Switches::DEFAULT, || {
        lowered("rv94b-bytes", BYTES).expect("emits").1
    });
    assert!(
        asm.contains("\tld a, b\n") || asm.contains("\tld a, c\n"),
        "{asm}"
    );
    ldh_gb::track_with(Switches::DEFAULT, || {
        must_agree("rv94b-bytes", BYTES, &ticks(40))
    });
}

/// Nit probe: a reload served from `B` or `C` that nothing reads stays as
/// a dead `ld a, r` before the next write of `A`. Red while holding bytes
/// adds such loads.
#[test]
#[ignore = "red probe: dead ld a, r after a served reload (rv94b-hold nit)"]
fn served_reloads_leave_no_dead_register_loads() {
    let on = ldh_gb::track_with(Switches::DEFAULT, || {
        lowered("rv94b-bytes", BYTES).expect("emits").1
    });
    let off = ldh_gb::track_with(
        Switches {
            hold_bytes: false,
            ..Switches::DEFAULT
        },
        || lowered("rv94b-bytes", BYTES).expect("emits").1,
    );
    let (n_on, n_off) = (dead_reg_loads(&on), dead_reg_loads(&off));
    assert!(
        n_on <= n_off,
        "dead ld a, r: {n_on} with hold_bytes, {n_off} without"
    );
}
