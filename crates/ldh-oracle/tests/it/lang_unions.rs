//! Leaf uodumq: union values on the ROM (03 ▸ Unions; 04 §5, ▸ Power-on;
//! 06 ▸ Data layout, ▸ Trace format ▸ Unions; patterns.md Errata 126): a
//! tag byte then the largest payload's bytes, constructed, copied, tested
//! by `is`, matched with payload binders and `if let`, held in `var`s,
//! scene and actor fields, records, locals, parameters and returns; the
//! layout names each payload field with the variant it belongs to, so
//! the oracle compares it while the tag holds that variant. Built through
//! gbcli and compared with the interpreter tick by tick.

use ldh_ir::{FieldWhen, Layout};

use crate::rv114_probes::{must_agree, ticks};

/// Values in `var`s, a record and a scene field: a `var` with no
/// initializer (its first variant, the payload at its defaults), a
/// construction leaving a payload field to its default, payloads of a
/// `u8`, an `i16`, a `bool`, a record holding a `v2` and a nested union,
/// copies, `is` as a branch and as a value, `match` with binders and a
/// guard, and `if let` binding two fields.
const VALUES: &str = r#"game UnionValues { target: dmg, edition: 1 }
record P { hp: u8, at: v2 }
union Mini { A, B(k: u8) }
union Shape { Dot, Box(w: u8, h: u8 = 4), Far(d: i16, lit: bool), Hold(p: P), Nest(m: Mini) }
union Lamp { On(level: u8 = 7), Off }
record Holder { tag: u8, sh: Shape }
var lamp: Lamp
var s: Shape
var t: Shape = .Box(w: 2)
var hold: Holder
var n: u8 = 0
var d16: i16 = 100
var area: u8 = 0
var fars: u8 = 0
var isbox: bool = false
var bw: u8 = 0
var deep: u8 = 0
var lit: u8 = 0
scene S {
  last: Shape = .Far(d: -3, lit: true)
  every frame {
    n += 1
    d16 -= 50
    last = s
    match n % 6 {
      0 => { s = .Dot }
      1 => { s = .Box(w: n) }
      2 => { s = Shape.Far(d: d16, lit: n % 4 == 2) }
      3 => { s = .Hold(p: P(hp: n, at: (3, 5))) }
      4 => { s = .Nest(m: .B(k: n)) }
      _ => { s = .Nest(m: .A) }
    }
    t = s
    hold.sh = t
    hold.tag = n
    match t {
      .Dot => { area = 0 }
      .Box(w, h) if w > 10 => { area = w + h }
      .Box(_, h) => { area = h }
      .Far(_, l) => { if l { area = 1 } else { area = 2 } }
      .Hold(p) => { area = p.hp + 1 }
      .Nest(.B(k)) => { area = k }
      .Nest(_) => { area = 99 }
    }
    if s is .Far { fars += 1 }
    isbox = hold.sh is .Box
    if let .Box(w, h) = s { bw = w + h }
    if let .Nest(m) = last {
      match m {
        .A => { deep += 1 }
        .B(k) => { deep = k }
      }
    }
    match lamp {
      .On(level) => { lit = level; lamp = .Off }
      .Off => { lamp = .On() }
    }
  }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_union_values_agree_with_the_interpreter() {
    must_agree("union-values", VALUES, &ticks(30));
}

/// Unions through calls and actors: a `fn` taking and returning a union,
/// a `proc` taking one and writing a `var`, a local holding one, a single
/// actor's union field and a pooled actor's, each matched and tested.
const CALLS: &str = r#"game UnionCalls { target: dmg, edition: 1 }
union Mini { A, B(k: u8) }
union Step { Go(dx: px, dy: px), Stay }
var m: Mini
var total: u8 = 0
var seen: u8 = 0
var moved: u8 = 0
fn grow(x: Mini) -> Mini {
  match x {
    .A => { return .B(k: 1) }
    .B(k) => { return .B(k: k +% 3) }
  }
}
proc tally(x: Mini) {
  match x {
    .A => { seen += 1 }
    .B(k) => { total +%= k }
  }
}
fn pick(n: u8) -> Step {
  if n % 3 == 0 { return .Stay }
  return .Go(dx: 1, dy: 2)
}
actor Bug 8x8 {
  mood: Mini = .A
  plan: Step
  t: u8 = 0
  every frame {
    mood = grow(mood)
    t +%= 1
    plan = pick(t)
    match plan {
      .Go(dx, dy) => { pos.x += dx; pos.y += dy }
      .Stay => { moved += 1 }
    }
  }
}
actor Pal 8x8 {
  mood: Mini
  every frame {
    let next = grow(mood)
    if next is .B { pos.y += 1 }
    mood = next
  }
}
pool pals: Pal[2]
scene S {
  spawn Bug()
  spawn Pal() in pals
  spawn Pal(mood: .B(k: 40)) in pals
  every frame {
    let here = m
    m = grow(here)
    tally(m)
    tally(.A)
  }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_unions_through_calls_and_actors_agree_with_the_interpreter() {
    must_agree("union-calls", CALLS, &ticks(30));
}

/// A payload field's default that runs a proc, left out by a
/// construction: it runs where the construction is evaluated, after the
/// reads to its left (review rv159 L3; pinned.rs).
const DEFAULTS: &str = r#"game UnionDefaults { target: dmg, edition: 1 }
union Q { Bump(v: u8 = bump(), w: u8), Calm }
var count: u8 = 0
var q: Q = .Calm
var got: u8 = 0
proc bump() -> u8 {
  count += 1
  return count
}
scene S {
  every frame {
    q = .Bump(w: count)
    match q {
      .Bump(v, w) => { got = v * 10 + w }
      .Calm => { got = 0 }
    }
  }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_an_effectful_payload_default_agrees_with_the_interpreter() {
    must_agree("union-defaults", DEFAULTS, &ticks(12));
}

/// A record `var` with no initializer starts at its fields' defaults (03
/// ▸ Records, Revision 203; 04 ▸ Power-on, Revision 210), as a union's
/// starts at its first variant's.
const RECORD_START: &str = r#"game RecordStart { target: dmg, edition: 1 }
record R { tempo: u8 = 120, step: u8 }
record Outer { r: R, k: i8 = -2 }
var r: R
var o: Outer
var n: u8 = 0
scene S {
  every frame { n +%= r.tempo; r.step += 1 }
  loop { yield }
}
start S
"#;

#[test]
fn a_record_var_with_no_initializer_starts_at_its_defaults_on_the_rom() {
    must_agree("record-start", RECORD_START, &ticks(4));
}

fn lowered_layout(name: &str, source: &str) -> Layout {
    let file = format!("{name}.ldh");
    let parses = vec![ldh_syntax::check(&file, source)];
    assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
    let checked = ldh_check::check(&parses);
    let lir = ldh_lower::lower(&checked).unwrap_or_else(|e| panic!("{name}: {e}"));
    ldh_lower::layout_map(&lir)
}

/// The layout names a union's tag and each payload field of each variant
/// with the tag it waits on, nested unions chained through their own
/// tags, in `var`s, records, scene fields and actor fields; the payload's
/// raw bytes are not compared.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_the_layout_names_each_payload_field_with_its_variant() {
    let layout = lowered_layout("union-values", VALUES);
    let when = |path: &str| -> Option<Option<FieldWhen>> {
        layout
            .fields()
            .find(|(p, _)| *p == path)
            .map(|(_, s)| s.when.clone())
    };
    let on = |field: &str, is: u8| {
        Some(Some(FieldWhen {
            field: field.into(),
            is,
            above: Vec::new(),
        }))
    };
    let within = |above: (&str, u8), field: &str, is: u8| {
        Some(Some(FieldWhen {
            field: field.into(),
            is,
            above: vec![FieldWhen {
                field: above.0.into(),
                is: above.1,
                above: Vec::new(),
            }],
        }))
    };
    assert_eq!(when("vars.s"), Some(None));
    assert_eq!(when("vars.s.w"), on("vars.s", 1));
    assert_eq!(when("vars.s.h"), on("vars.s", 1));
    assert_eq!(when("vars.s.d"), on("vars.s", 2));
    assert_eq!(when("vars.s.lit"), on("vars.s", 2));
    assert_eq!(when("vars.s.p.hp"), on("vars.s", 3));
    assert_eq!(when("vars.s.p.at.y"), on("vars.s", 3));
    assert_eq!(when("vars.s.m"), on("vars.s", 4));
    assert_eq!(when("vars.s.m.k"), within(("vars.s", 4), "vars.s.m", 1));
    assert_eq!(when("vars.hold.sh"), Some(None));
    assert_eq!(when("vars.hold.sh.w"), on("vars.hold.sh", 1));
    assert_eq!(when("vars.lamp.level"), on("vars.lamp", 0));
    assert_eq!(when("scene_fields.last.d"), on("scene_fields.last", 2));
    assert!(
        !layout.fields().any(|(p, _)| p.contains('#')),
        "a payload's raw bytes are compared"
    );
    let calls = lowered_layout("union-calls", CALLS);
    let actor = calls
        .fields()
        .find(|(p, _)| *p == "actors.Bug[0].plan.dx")
        .map(|(_, s)| s.when.clone());
    assert_eq!(
        actor,
        Some(Some(FieldWhen {
            field: "actors.Bug[0].plan".into(),
            is: 0,
            above: Vec::new()
        }))
    );
}

/// `guard let` (and `let … else`) on a variant, in a scene's script and
/// in a `proc`; and a payload wide enough that a held union's bytes run
/// past the eight HRAM temporaries, so a `u16` field read across that
/// end is gathered into a temporary of its own.
const PATTERNS: &str = r#"game UnionPatterns { target: dmg, edition: 1 }
union W { Big(a: u8, b: u8, c: u8, d: u8, e: u8, f: u8, g: u16), Small(k: u8) }
var w: W = .Small(k: 1)
var n: u8 = 0
var sum: u16 = 0
var smalls: u8 = 0
var skips: u8 = 0
proc only_small(x: W) {
  guard let .Small(k) = x else { return }
  smalls +%= k
}
scene S {
  every frame {
    n += 1
    if n % 3 == 0 {
      w = .Big(a: n, b: 2, c: 3, d: 4, e: 5, f: 6, g: 1000)
    } else {
      w = .Small(k: n)
    }
    only_small(w)
    match w {
      .Big(a, _, _, _, _, f, g) => { sum +%= g + (a as u16) + (f as u16) }
      .Small(k) => { sum +%= k as u16 }
    }
  }
  loop {
    let .Big(a, _, _, _, _, _, g) = w else {
      skips += 1
      yield
      continue
    }
    sum +%= (n as u16) * 3 + (a as u16)
    sum +%= g
    yield
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_guard_let_and_wide_payloads_agree_with_the_interpreter() {
    must_agree("union-patterns", PATTERNS, &ticks(20));
}

/// A menu's `Choice` kept in a local, then matched and tested:
/// `.Pick(index)` for A, `.Back` for B (04 §9). (A `var` of type `Choice`
/// is refused by the interpreter, "a store of this type".)
const MENU: &str = r#"game UnionMenu { target: dmg, edition: 1 }
var got: u8 = 0
var backs: u8 = 0
scene S {
  messages rows 4 at row 14
  wait 1
  loop {
    let c = await menu ["NORTH", "SOUTH", "EAST"] wrap
    match c {
      .Pick(i) => { got = got *% 4 +% i }
      .Back => { backs += 1 }
    }
    if c is .Back { got +%= 100 }
    wait 1
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_kept_menu_choice_agrees_with_the_interpreter() {
    let presses: &[(u32, &[&str])] = &[
        (5, &["down"]),
        (7, &["a"]),
        (12, &["b"]),
        (16, &["up"]),
        (18, &["a"]),
    ];
    must_agree("union-menu", MENU, &crate::text_waits::input(30, presses));
}

/// A scene's `ring` of unions, which the union's leaves newly let a ring
/// hold: pushed, popped through `let … else` in a `proc`, and matched.
const RING: &str = r#"game UnionRing { target: dmg, edition: 1 }
union Ev { Hit(dmg: u8), Heal(amt: u16), Miss }
var hp: u16 = 500
var misses: u8 = 0
proc take() {
  let e = S.log.pop() else { return }
  match e {
    .Hit(d) => { hp -= d as u16 }
    .Heal(a) => { hp += a }
    .Miss => { misses += 1 }
  }
}
scene S {
  log: ring<Ev, 3>
  n: u8 = 0
  loop {
    n += 1
    if n % 3 == 0 { log.push(.Hit(dmg: n)) }
    if n % 4 == 0 { log.push(.Heal(amt: 300)) }
    if n % 5 == 0 { log.push(.Miss) }
    if n % 2 == 0 { take() }
    yield
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_ring_of_unions_agrees_with_the_interpreter() {
    must_agree("union-ring", RING, &ticks(30));
}
