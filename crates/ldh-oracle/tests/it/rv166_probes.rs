//! Review rv166's probes of the seamless goto (leaf HHg8Nu) and of
//! computed shifts, ranges and whole-array arguments (leaf pxkDP6) on the
//! ROM: each program is built through gbcli and compared with the
//! interpreter tick by tick. A red probe is a finding.

use crate::rv114_probes::{agrees_or_is_refused, must_agree, ticks};

/// Computed shifts of the widths lang_shifts.rs leaves out: `u32` and
/// `i32` values, and `fx` and `px` (raw bits, 16 and 24 wide).
const WIDE_SHIFTS: &str = r#"game Rv166Shifts { target: dmg, edition: 1 }
let COUNTS: u8[10] = [0, 1, 7, 8, 15, 16, 23, 24, 31, 32]
var t: u8 = 0
var k: u8 = 0
var a: u32 = 0x80000001
var b: i32 = -2000000000
var f: fx = -3.5
var p: px = -100.25
var a1: u32 = 0
var a2: u32 = 0
var b1: i32 = 0
var b2: i32 = 0
var f1: fx = 0
var f2: fx = 0
var p1: px = 0
var p2: px = 0
scene S {
  every frame {
    k = COUNTS[t % 10]
    a1 = a << k
    a2 = a >> k
    b1 = b << k
    b2 = b >> k
    f1 = f << k
    f2 = f >> k
    p1 = p << k
    p2 = p >> k
    t += 1
  }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv166_computed_shifts_of_wide_and_fixed_values() {
    must_agree("rv166-wide-shifts", WIDE_SHIFTS, &ticks(22));
}

/// Inclusive ranges at signed bounds and the `u16` maximum, with computed
/// starts; a computed end in a `fn` whose body calls a `fn` with its own
/// range (the end's temporary kept across the call); nested `break`,
/// `continue` and `return`.
const RANGES: &str = r#"game Rv166Ranges { target: dmg, edition: 1 }
var t: u8 = 0
var lo: i8 = 0
var hi: i16 = 0
var w: u16 = 0
var a: u16 = 0
var b: u16 = 0
var c: u16 = 0
var d: u16 = 0
var e: u8 = 0
fn inner(n: u8) -> u8 {
  var s: u8 = 0
  for j in 0..n { s +%= j }
  return s
}
fn outer(n: u8, m: u8) -> u16 {
  var s: u16 = 0
  for i in (n / 2)..(n + m) {
    s += inner(i % 6) as u16
    for j in 0..=i {
      if j == 3 { continue }
      if j > 5 { break }
      s += 1
    }
    if s > 400 { return s }
  }
  return s
}
scene S {
  every frame {
    lo = 120 + ((t % 8) as i8)
    a = 0
    for i in lo..=127 { a += 1 }
    hi = -32760 - ((t % 9) as i16)
    b = 0
    for i in (-32768 as i16)..=hi { b += 1 }
    w = 65530 + ((t % 6) as u16)
    c = 0
    for i in w..=(65535 as u16) { c += 1 }
    d = outer(t % 12, t % 5)
    e = 0
    for i in (t % 4)..=(t % 3) { e += 1 }
    t += 1
  }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv166_ranges_at_type_bounds_and_nested_exits() {
    must_agree("rv166-ranges", RANGES, &ticks(20));
}

/// A `px` array of 90 elements (270 bytes) passed whole to a `fn`: were
/// it built, the statics would place it from a page's start, element 85's
/// three bytes would straddle the page (offsets 255 to 257), and
/// code.rs ▸ ind_hl adds an offset to the low byte alone. It is refused,
/// since the parameter's scratch slot passes the frame's page, so no
/// array a parameter reads crosses a page.
const PX_PAGE: &str = r#"game Rv166PxPage { target: dmg, edition: 1 }
var xs: px[90]
var t: u8 = 0
var got: px = 0
var direct: px = 0
fn at(v: px[90], i: u8) -> px {
  return v[i]
}
scene S {
  every frame {
    xs[84 + (t % 3)] = 300.5 + (t as px)
    got = at(xs, 84 + (t % 3))
    direct = xs[84 + (t % 3)]
    t += 1
  }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv166_px_array_argument_element_across_a_page() {
    agrees_or_is_refused(
        "rv166-px-page",
        PX_PAGE,
        &ticks(6),
        "a callable whose frame passes one page",
    );
}

/// A `u8[300]` array passed whole to a `fn`, read at a constant index past
/// 255 (its leaf through the pointer, offset 280); the array's elements
/// are their indexes mod 251, so element 280 is 29 and element 24 is 24.
/// Refused as the `px` one is.
fn big_const_index() -> String {
    let items: Vec<String> = (0..300).map(|i| (i % 251).to_string()).collect();
    format!(
        r#"game Rv166BigIndex {{ target: dmg, edition: 1 }}
var xs: u8[300] = [{}]
var t: u8 = 0
var got: u8 = 0
var low: u8 = 0
fn far(v: u8[300]) -> u8 {{
  return v[280]
}}
fn near(v: u8[300]) -> u8 {{
  return v[24]
}}
scene S {{
  every frame {{
    got = far(xs)
    low = near(xs)
    t += 1
  }}
  loop {{ yield }}
}}
start S
"#,
        items.join(", ")
    )
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv166_big_array_argument_at_a_constant_index_past_255() {
    agrees_or_is_refused(
        "rv166-big-index",
        &big_const_index(),
        &ticks(4),
        "a callable whose frame passes one page",
    );
}

/// A program whose only seamless gotos are unfaded: seamless.asm's
/// SeamTick calls FadeIn, which only a program with a fade embeds.
const SEAM_UNFADED: &str = r#"game Rv166SeamPlain { target: dmg, edition: 1 }
var n: u8 = 0
scene A {
  every frame { n += 1 }
  wait 2
  goto B seamless
}
scene B {
  every frame { n += 1 }
  wait 3
  goto A seamless
}
start A
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv166_a_program_with_only_unfaded_seamless_gotos_builds() {
    must_agree("rv166-seam-unfaded", SEAM_UNFADED, &ticks(12));
}

/// A seamless change into a scene with no map that allows tearing: its
/// first tick's group is the exempt one (ldh-interp queue.rs ▸
/// seamless_draw sets `Tearing::Exempt`, which an opted-in write leaves
/// exempt), and here it is over one drain's budget, so it drains over two
/// ticks with no tear counted. (The unreached faded goto embeds the
/// fade, which rv166_a_program_with_only_unfaded_seamless_gotos_builds
/// shows a program needs.)
const SEAM_TEAR: &str = r#"game Rv166SeamTear { target: dmg, edition: 1 }
var n: u8 = 0
scene A {
  every frame { n += 1 }
  wait 2
  goto B seamless
}
scene B allow tear {
  every frame { n += 1 }
  text "ABCDEFGHIJKLMNOPQRST" at (0, 0)
  text "BCDEFGHIJKLMNOPQRSTA" at (0, 1)
  text "CDEFGHIJKLMNOPQRSTAB" at (0, 2)
  text "DEFGHIJKLMNOPQRSTABC" at (0, 3)
  text "EFGHIJKLMNOPQRSTABCD" at (0, 4)
  text "FGHIJKLMNOPQRSTABCDE" at (0, 5)
  text "GHIJKLMNOPQRSTABCDEF" at (0, 6)
  text "HIJKLMNOPQRSTABCDEFG" at (0, 7)
  text "IJKLMNOPQRSTABCDEFGH" at (0, 8)
  text "JKLMNOPQRSTABCDEFGHI" at (0, 9)
  text "KLMNOPQRSTABCDEFGHIJ" at (0, 10)
  text "LMNOPQRSTABCDEFGHIJK" at (0, 11)
  loop {
    if n == 250 { goto A seamless fade 2 }
    yield
  }
}
start A
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv166_seamless_start_into_an_allow_tear_scene_with_no_map() {
    must_agree("rv166-seam-tear", SEAM_TEAR, &ticks(10));
}

/// Two scenes that try a `goto` every tick: B's handler a faded seamless
/// one back to A, A's an unfaded one to B (to a screen-sized map, whose
/// draw drains over three ticks), so each change's first tick that lets a
/// goto through is the one both executors take; A writes text in its
/// last ticks, so the draw queues behind a backlog; an actor's handler
/// and a race's first branch in B try gotos too, and the race's other
/// branch counts the ticks it runs (the goto in the first branch, the
/// parent's, since one in a later branch is
/// rv166_a_blocked_goto_in_a_race_branch_ends_the_race's finding).
fn pingpong() -> String {
    let row = |i: usize| -> String {
        (0..20)
            .map(|j| if (i + j).is_multiple_of(3) { '#' } else { '.' })
            .collect()
    };
    let big: Vec<String> = (0..18).map(row).collect();
    format!(
        r#"game Rv166Ping {{ target: dmg, edition: 1 }}
tiles tt (empty, wall)
map small cell 8 legend {{ '.': empty, '#': wall }} """
#..#
.##.
"""
map big cell 8 legend {{ '.': empty, '#': wall }} """
{}
"""
var t: u8 = 0
var trips: u8 = 0
var loads: u8 = 0
var seen: bool = false
var raced: u8 = 0
var in_b: u8 = 0
actor Dot 8x8 {{
  every frame {{
    if t % 7 == 3 {{ goto A }}
  }}
  loop {{ yield }}
}}
pool dots: Dot[1]
scene A allow tear {{
  map small
  every frame {{
    t += 1
    seen = loading
    if loading {{ loads += 1 }}
    if t > 3 && trips < 6 {{
      trips += 1
      goto B seamless
    }}
  }}
  text "ABCDEFGHIJKLMNOPQRST" at (0, 5)
  text "BCDEFGHIJKLMNOPQRSTA" at (0, 6)
  text "CDEFGHIJKLMNOPQRSTAB" at (0, 7)
  text "DEFGHIJKLMNOPQRSTABC" at (0, 8)
  text "EFGHIJKLMNOPQRSTABCD" at (0, 9)
  text "FGHIJKLMNOPQRSTABCDE" at (0, 10)
  loop {{ yield }}
}}
scene B {{
  map big
  every frame {{
    t += 1
    in_b += 1
    seen = loading
    if loading {{ loads += 1 }}
    goto A seamless fade 2
  }}
  spawn Dot() in dots
  race {{
    wait 2
    goto A seamless fade 3
  }} with {{
    loop {{
      raced += 1
      yield
    }}
  }}
}}
start A
"#,
        big.join("\n")
    )
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv166_gotos_every_tick_across_seamless_changes() {
    must_agree("rv166-pingpong", &pingpong(), &ticks(90));
}

/// A `goto` the change blocks, in a race's branch: it stops the trail and
/// so ends the race (ldh-interp control.rs ▸ goto_stmt returns Stop
/// whether or not the goto changes anything), so the other branch's count
/// stops in that tick, through the fade-out in which the old scene runs on.
const BLOCKED_IN_RACE: &str = r#"game Rv166Blocked { target: dmg, edition: 1 }
var t: u8 = 0
var raced: u8 = 0
var after: u8 = 0
scene A {
  every frame {
    t += 1
    if t == 2 { goto B seamless fade 6 }
  }
  race {
    loop {
      raced += 1
      yield
    }
  } with {
    wait 3
    goto B
  }
  after = 1
}
scene B {
  every frame { t += 1 }
  loop { yield }
}
start A
"#;

#[test]
fn rv166_a_blocked_goto_in_a_race_branch_ends_the_race() {
    must_agree("rv166-blocked-race", BLOCKED_IN_RACE, &ticks(14));
}

/// The common shape: a race whose later branch makes the faded change
/// itself (accepted, not blocked); through the fade-out the old scene's
/// other trails run on, but this trail stopped at the goto, so its first
/// branch counts no more.
const FADE_FROM_BRANCH: &str = r#"game Rv166FadeBranch { target: dmg, edition: 1 }
var t: u8 = 0
var raced: u8 = 0
var at: u8 = 0
scene A {
  every frame { t += 1 }
  race {
    loop {
      raced += 1
      yield
    }
  } with {
    wait 3
    at = t
    goto B seamless fade 6
  }
}
scene B {
  every frame { t += 1 }
  loop { yield }
}
start A
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv166_a_faded_goto_in_a_race_branch_ends_the_race() {
    must_agree("rv166-fade-branch", FADE_FROM_BRANCH, &ticks(14));
}

/// The same with no race: a blocked goto stops its trail, whose loop
/// counts no more.
const BLOCKED_PLAIN: &str = r#"game Rv166BlockedPlain { target: dmg, edition: 1 }
var t: u8 = 0
var n: u8 = 0
scene A {
  every frame {
    t += 1
    if t == 2 { goto B seamless fade 6 }
  }
  loop {
    n += 1
    if n == 4 { goto B }
    yield
  }
}
scene B {
  every frame { t += 1 }
  loop { yield }
}
start A
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv166_a_blocked_goto_stops_its_trail() {
    must_agree("rv166-blocked-plain", BLOCKED_PLAIN, &ticks(14));
}
