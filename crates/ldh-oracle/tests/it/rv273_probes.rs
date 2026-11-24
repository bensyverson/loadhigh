//! Review rv273's probes of std.shmup's byte-angle built-ins on the ROM:
//! extremes of `angle_of`, `aim` and `rotated` that the sampled sweep in
//! angles.rs may miss, compared with the interpreter.

use crate::rv114_probes::{must_agree, ticks};

/// Every `i8` value in both axes' roles, so `-128.0` (raw -32768), the
/// equal-magnitude diagonals and the 255/256 ratio edge all occur.
const EXTREMES: &str = r#"game Extremes { target: dmg, edition: 1 }
var t: u8 = 0
var a1: u8 = 0
var a2: u8 = 0
var a3: u8 = 0
var a4: u8 = 0
var r1: vel2 = (0, 0)
scene S {
  every frame {
    let x: fx = (t as! i8) as fx
    let y: fx = ((t *% 7) as! i8) as fx
    a1 = angle_of((x, y))
    a2 = angle_of((x, x))
    a3 = angle_of((x * 0.99609375, x))
    a4 = angle_of((x, x * 0.99609375))
    r1 = rotated((x, y), t)
    t +%= 1
  }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: rv273 probe"]
fn prerelease_rv273_angle_extremes() {
    must_agree("rv273-ext", EXTREMES, &ticks(260));
}

/// `aim` over whole-pixel offsets that wrap the 24-bit difference and at
/// every `dirs`.
const AIMS: &str = r#"game Aims { target: dmg, edition: 1 }
var t: u8 = 0
var v1: vel2 = (0, 0)
var v2: vel2 = (0, 0)
var v3: vel2 = (0, 0)
var v4: vel2 = (0, 0)
var v5: vel2 = (0, 0)
scene S {
  every frame {
    let to: v2 = (((t as! i8) as px) * 3, (((t *% 5) as! i8) as px) * 3)
    v1 = aim((0, 0), to, 2, 1)
    v2 = aim((0, 0), to, 1.5, 2)
    v3 = aim((10, 10), to, 3, 16)
    v4 = aim((0, 0), to, 1, 64)
    v5 = aim((0, 0), to, 0.5, 128)
    t +%= 1
  }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: rv273 probe"]
fn prerelease_rv273_aim_dirs() {
    must_agree("rv273-aim", AIMS, &ticks(260));
}

/// `x op= flat` through a pool slot (the in-place wide add of chain.rs): u16,
/// i16, px and fx fields, constant and variable right operands, adds and
/// subtracts that carry and borrow across every byte, slots with an odd
/// stride so some straddle a page.
const IN_PLACE: &str = r#"game InPlace { target: dmg, edition: 1 }
actor Big 8x8 {
  a: u16 = 65530
  b: i16 = -3
  c: px = 1
  d: fx = 0.5
  w: u32 = 4294967290
}
pool bigs: Big[14]
var k16: u16 = 7
var ki: i16 = -1000
var kp: px = 0.75
var kf: fx = 1.25
var k32: u32 = 70000
scene S {
  every frame {
    for s in bigs {
      s.a +%= k16
      s.b -%= ki
      s.c +%= kp
      s.d -%= kf
      s.w +%= k32
    }
    for s in bigs {
      s.a -%= 300
      s.b +%= 12345
      s.c -%= 2.5
      s.d +%= 100
      s.w -%= 5
    }
  }
  repeat 14 { spawn Big(pos: (8, 8)) in bigs }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: rv273 probe"]
fn prerelease_rv273_in_place_wide_add() {
    must_agree("rv273-inplace", IN_PLACE, &ticks(40));
}

/// Spawn parameters beside other parameters: two pool parameters in a proc
/// with a scalar between them, three pools of two kinds reaching one proc, a
/// spawn into each parameter and one into a parameter passed on.
const TWO_PARAMS: &str = r#"game TwoParams { target: dmg, edition: 1 }
protocol Projectile { vel: vel2 }
actor Shot: Projectile 8x8 { vel: vel2 = (0, 0); hp: u8 = 1 }
actor Bolt: Projectile 8x8 { hp: u8 = 3; vel: vel2 = (0, 0) }
pool s1: Shot[2]
pool s2: Shot[3]
pool b1: Bolt[2]
var got: u8 = 0
var tag: u8 = 0
proc both(first: pool Projectile, n: u8, second: pool Projectile, x: px) -> u8 {
  var made: u8 = 0
  if let a = spawn Projectile(pos: (x, 10), vel: (n as fx, 0)) in second { made += 1 }
  if let a = spawn Projectile(pos: (x, 20), vel: (1, n as fx)) in first { made += 10 }
  return made
}
proc shots_only(into: pool Shot, k: u8) {
  spawn Shot(pos: (k as px, 30), hp: k) in into
}
proc relay(a: pool Shot, b: pool Shot) {
  shots_only(b, 5)
  shots_only(a, 6)
}
scene S {
  got = both(s1, 3, b1, 40)
  got += both(b1, 4, s2, 50)
  got += both(s2, 2, s1, 60)
  relay(s2, s1)
  relay(s1, s2)
  tag += 1
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: rv273 probe"]
fn prerelease_rv273_spawn_two_pool_params() {
    must_agree("rv273-twoparams", TWO_PARAMS, &ticks(6));
}

/// The 120-frame boundary: a second tick that burns `n` spins (about 240 a
/// frame) passes or is `TickTooLong`; the frames it took are the difference
/// of the two stops' frames. The largest passing delta must be at most 120
/// and the smallest failing one past it, with nothing passing past 120 and
/// nothing failing at or under it.
fn burn_game(n: u32) -> String {
    format!(
        r#"game Spin {{ target: dmg, edition: 1 }}
var spin: u16 = 0
proc burn(n: u16) {{
  for i in 0..n {{ spin +%= i }}
}}
scene Work {{
  yield
  burn({n})
  loop {{ yield }}
}}
start Work
"#
    )
}

/// `Ok(frames the burning tick took)` or `Err(())` for `TickTooLong`.
fn burn_tick(n: u32) -> Option<Result<i64, ()>> {
    use ldh_oracle::gbcli::{HarnessError, Plan, Serve, Steps, Symbols};
    let bin = crate::support::gbcli()?;
    let name = format!("rv273-burn-{n}");
    let src = burn_game(n);
    let parses = vec![ldh_syntax::check("burn.ldh", &src)];
    let checked = ldh_check::check(&parses);
    let lir = crate::built_roms::optimized(ldh_lower::lower(&checked).expect("lowers"));
    let asm = ldh_gb::emit(&lir).expect("emits");
    let layout = ldh_lower::layout_map(&lir);
    let work = crate::support::workdir("rv273", &name);
    let rom = crate::built_roms::build(&bin, &work, &name, &asm)?;
    let sym = std::fs::read_to_string(rom.with_extension("sym")).unwrap();
    let plan = Plan::new(&layout, &Symbols::parse(&sym)).unwrap();
    let mut serve = Serve::start(&bin, &work, Some((&name, &rom))).unwrap();
    let (mut steps, _) = Steps::start(&mut serve, &plan).unwrap();
    let first = steps
        .tick_writing(&mut serve, &plan, &[], &[], &[], &[])
        .unwrap();
    Some(
        match steps.tick_writing(&mut serve, &plan, &[], &[], &[], &[]) {
            Ok(second) => Ok(second.frame - first.frame),
            Err(HarnessError::TickTooLong { tick, frames, .. }) => {
                assert_eq!((tick, frames), (1, 120));
                Err(())
            }
            Err(e) => panic!("{e}"),
        },
    )
}

#[test]
#[ignore = "pre-release: rv273 probe"]
fn prerelease_rv273_boundary_is_exactly_120_frames() {
    let (mut lo, mut hi) = (20_000u32, 40_000u32);
    if burn_tick(lo).is_none() {
        return;
    }
    // lo passes, hi fails: find the edge.
    assert!(burn_tick(lo).unwrap().is_ok());
    assert!(burn_tick(hi).unwrap().is_err());
    while hi - lo > 1 {
        let mid = (lo + hi) / 2;
        match burn_tick(mid).unwrap() {
            Ok(_) => lo = mid,
            Err(()) => hi = mid,
        }
    }
    let last_ok = burn_tick(lo).unwrap().unwrap();
    eprintln!("edge: {lo} spins pass in {last_ok} frames; {hi} fail");
    assert!(
        (119..=120).contains(&last_ok),
        "the largest passing tick took {last_ok} frames"
    );
}
