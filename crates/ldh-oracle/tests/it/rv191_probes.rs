//! Review rv191's probes of f1d6606d (array elements in the trace, read
//! blocks, element reads and writes on the ROM) and 3c307b78 (`sin`, `cos`,
//! `for (i, a) in pool`): small programs built through gbcli and compared
//! with the interpreter tick by tick. Each asserts what the language
//! requires, so a red probe is a finding.

use ldh_ir::Input;
use ldh_oracle::gbcli::{Plan, Serve, Symbols, run_rom};
use ldh_oracle::{Comparison, compare};

use crate::built_roms::build;
use crate::support::{Case, gbcli, interpret, workdir};

/// The comparison of `source`'s ROM with the interpreter over `input`,
/// or None where gbcli is missing; panics on a refusal.
fn compared(name: &str, source: &str, input: &str) -> Option<Comparison> {
    let bin = gbcli()?;
    let file = format!("{name}.ldh");
    let parses = vec![ldh_syntax::check(&file, source)];
    assert!(
        parses[0].errors().is_empty(),
        "{name}: {:?}",
        parses[0].errors()
    );
    let checked = ldh_check::check(&parses);
    let errs: Vec<_> = checked
        .diagnostics
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| format!("{:?} {}", d.code, d.message))
        .collect();
    assert!(errs.is_empty(), "{name}: checker errors {errs:?}");
    let lir = crate::built_roms::optimized(ldh_lower::lower(&checked).expect("lowers"));
    let asm = ldh_gb::emit(&lir).expect("emits");
    let layout = ldh_lower::layout_map(&lir);
    let work = workdir("rv191", name);
    let rom = build(&bin, &work, name, &asm)?;
    let sym = std::fs::read_to_string(rom.with_extension("sym")).expect("the ROM's .sym");
    let plan = Plan::new(&layout, &Symbols::parse(&sym)).expect("the lowered layout");
    let input = Input::from_json(input).unwrap();
    let mut serve =
        Serve::start(&bin, &work, Some((&format!("rv191-{name}"), &rom))).expect("gbcli serve");
    let records = run_rom(&mut serve, &plan, &input).expect("the ROM runs");
    let c = Case {
        name: name.into(),
        program: name.into(),
        input,
        layout,
    };
    let v = compare(&interpret(&c, source), &records, &plan.scope(), "rom");
    assert!(v.fields > 0, "{name}: nothing compared");
    Some(v)
}

/// Agrees, and every element the interpreter traces is compared.
fn agrees_on_every_element(name: &str, source: &str, input: &str) {
    let Some(v) = compared(name, source, input) else {
        eprintln!("skipped {name}: no gbcli");
        return;
    };
    assert!(v.agrees(), "{name} diverges:\n{v}");
    let one_sided: Vec<_> = v.not_compared.iter().filter(|p| p.contains('[')).collect();
    assert!(
        one_sided.is_empty(),
        "{name}: elements compared on one side only: {one_sided:?}"
    );
}

fn ticks(n: u32) -> String {
    format!(r#"{{"ticks": {n}, "keys": [], "pokes": []}}"#)
}

/// `sin` and `cos` at every one of the 256 angles, negative halves
/// included, read as `fx`, compared below zero, and widened to `i16` and
/// `i32`, in a handler and in a `fn`'s frame.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv191_sin_cos_every_angle_and_wide_contexts() {
    agrees_on_every_element(
        "sinall",
        r"game SinAll { target: dmg, edition: 1 }
var a: u8 = 0
var s: fx = 0
var c: fx = 0
var neg: bool = false
var big: i16 = 0
var wide: i32 = 0
var m: fx = 0
fn tw(k: u8) -> fx {
  let j = k +% 1
  return sin(j) - cos(k)
}
scene S {
  every frame {
    s = sin(a)
    c = cos(a)
    neg = sin(a) < 0
    big = floor(sin(a) * 100) as i16
    wide = (floor(cos(a) * 64) as i32) * 1000
    m = tw(a)
    a +%= 1
  }
}
start S
",
        &ticks(260),
    );
}

/// `sin` and `cos` of constant angles at run time, of an element read
/// at a computed index, of an actor's field, and `cos` of 192..255
/// (where the quarter turn wraps).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv191_sin_cos_of_constants_elements_and_fields() {
    agrees_on_every_element(
        "sinconst",
        r"game SinConst { target: dmg, edition: 1 }
var angles: u8[4] = [0, 64, 200, 255]
var k: u8 = 0
var s: fx = 0
var e: fx = 0
var f: fx = 0
actor R 8x8 {
  turn: u8 = 190
  out: fx = 0
  every frame {
    out = cos(turn)
    turn +%= 3
  }
}
scene S {
  spawn R(pos: (8, 8))
  every frame {
    s = sin(77) + cos(200) - cos(255)
    e = sin(angles[k % 4]) + cos(angles[(k + 1) % 4])
    k += 1
  }
  loop { yield }
}
start S
",
        &ticks(40),
    );
}

/// `for (i, a) in pool` nested in itself and in another pool's walk, in
/// a `fn` called from the walk's body, after a member killed mid-walk by
/// an inner walk, and in an actor's own handler; slots freed and filled
/// again.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv191_pair_walks_nested_killed_and_in_fns() {
    agrees_on_every_element(
        "pairnest",
        r"game PairNest { target: dmg, edition: 1 }
actor M 8x8 {
  v: u8 = 0
}
actor N 8x8 {
  w: u8 = 0
  every frame {
    for (i, m) in ms {
      w = w +% i +% m.v
    }
  }
}
pool ms: M[5]
pool ns: N[3]
var acc: u16 = 0
var after: u16 = 0
var seen: u8 = 0
var t: u8 = 0
fn count_from(k: u8) -> u8 {
  var n: u8 = 0
  for (j, m) in ms {
    if j >= k { n += 1 }
  }
  return n
}
fn ns_count(k: u8) -> u8 {
  var n: u8 = 0
  for (j, x) in ns {
    n = n +% j +% k
  }
  return n
}
proc cull(k: u8) {
  for (j, m) in ms {
    if j == k { kill m }
  }
}
scene S {
  every frame {
    t += 1
    acc = 0
    seen = 0
    for (i, m) in ms {
      acc = acc + (i as u16) * 10 + (ns_count(i) as u16)
      if t == 3 && i == 0 { cull(3) }
      after = after +% (i as u16) * 7 +% (count_from(i) as u16)
      seen = seen * 2 + i
      if t == 6 && i == 1 { kill m }
    }
    if t == 9 { spawn M(v: 99) in ms }
  }
  spawn M(v: 10) in ms
  spawn M(v: 20) in ms
  spawn M(v: 30) in ms
  spawn M(v: 40) in ms
  spawn M(v: 50) in ms
  spawn N() in ns
  spawn N() in ns
  wait 100
}
start S
",
        &ticks(16),
    );
}

/// A pool parameter typed by a protocol, given two pools of different
/// lengths: each walk's `i` counts its own pool's slots.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv191_pair_walk_over_protocol_pool_parameter() {
    agrees_on_every_element(
        "pairproto",
        r"game PairProto { target: dmg, edition: 1 }
protocol Tagged { v: u8 }
actor A: Tagged 8x8 {
  v: u8 = 0
}
actor B: Tagged 8x8 {
  v: u8 = 0
}
pool aa: A[2]
pool bs: B[6]
var tot: u16 = 0
var hi: u8 = 0
proc sum(xs: pool Tagged) {
  for (i, x) in xs {
    tot = tot +% (i as u16) * 5 +% 1
    if i > hi { hi = i }
  }
}
scene S {
  every frame {
    sum(aa)
    sum(bs)
  }
  spawn A() in aa
  spawn A() in aa
  spawn B() in bs
  spawn B() in bs
  spawn B() in bs
  spawn B() in bs
  spawn B() in bs
  wait 100
}
start S
",
        &ticks(8),
    );
}

/// Arrays of unions, of `v2`s, of `bool`s, of enums and nested arrays,
/// written whole and by element; a 2-byte array of 40 elements (a read
/// block) beside narrow fields; scene fields' arrays in two scenes; an
/// actor's array field while the actor lives and after it ends.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv191_array_shapes_compared_on_both_sides() {
    agrees_on_every_element(
        "arrshapes",
        r"game ArrShapes { target: dmg, edition: 1 }
enum Mood { calm, angry, sad }
union Shot { Idle, Dart(dx: i8), Beam(len: u16, hot: bool) }
record Cell { p: v2, m: Mood, lit: bool }
var shots: Shot[3]
var cells: Cell[2]
var grid: u8[4][3]
var big: u16[40]
var after: u8 = 0
var flags: bool[5]
var t: u8 = 0
actor H 8x8 {
  bag: i8[3] = [1, -2, 3]
  every frame {
    bag[1] -%= 5
    if t == 7 { kill self }
  }
}
scene One {
  near: i16[3] = [100, -200, 300]
  spawn H(pos: (8, 8))
  every frame {
    t += 1
    near[2] +%= 1000
    if t % 2 == 0 {
      shots[t % 3] = Shot.Dart(dx: 0 - (t as! i8))
    } else {
      shots[t % 3] = Shot.Beam(len: (t as u16) * 300, hot: t > 4)
    }
    shots[0] = shots[(t + 1) % 3]
    cells[t % 2].p = (t as px, 0 - (t as px))
    if t % 3 == 0 { cells[t % 2].m = Mood.sad } else { cells[t % 2].m = Mood.angry }
    cells[1].lit = !cells[1].lit
    grid[t % 4][t % 3] +%= t
    big[t % 40] = (t as u16) * 1000
    big[39] +%= 7
    after = t
    flags[t % 5] = !flags[t % 5]
    if t == 10 { goto Two }
  }
}
scene Two {
  far: u8[6] = [9, 8, 7, 6, 5, 4]
  every frame {
    t += 1
    far[3] = t
    big[0] = big[39]
  }
}
start One
",
        &ticks(16),
    );
}

/// Actors' array fields in a pool whose slots are never all spawned, and
/// an array no code writes, a long one (a read block) and a short one:
/// the ROM's never-written bytes must not stop the run.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv191_arrays_in_slots_never_spawned() {
    agrees_on_every_element(
        "unspawned",
        r"game Unspawned { target: dmg, edition: 1 }
actor H 8x8 {
  log: u8[40]
  few: u8[2]
  n: u8 = 0
  every frame {
    n += 1
    log[3] = n
  }
}
pool hs: H[4]
var idle: u16[40]
var tiny: u8[3]
var t: u8 = 0
scene S {
  spawn H(pos: (8, 8)) in hs
  every frame {
    t += 1
    if t == 5 { spawn H(pos: (16, 8)) in hs }
  }
  loop { yield }
}
start S
",
        &ticks(10),
    );
}

/// F2: a union's payload under seven levels of records in arrays: its
/// fields are compared, not left to the interpreter's side alone. ldh-lower
/// composite.rs ▸ views_in stops at a depth of 16 calls, and an array of
/// records now costs two, so the layout has the tag but no `u.k`, which the
/// interpreter traces: the comparison agrees (only `not_compared` lists
/// it), and `ldh test --on rom` ignores it.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv191_union_payload_deep_in_arrays_of_records() {
    agrees_on_every_element(
        "deepunion",
        r"game DeepUnion { target: dmg, edition: 1 }
union U { A, B(k: u8) }
record L8 { u: U }
record L7 { a: L8[1] }
record L6 { a: L7[1] }
record L5 { a: L6[1] }
record L4 { a: L5[1] }
record L3 { a: L4[1] }
record L2 { a: L3[1] }
record L1 { a: L2[1] }
var deep: L1
var t: u8 = 0
scene S {
  every frame {
    t += 1
    deep.a[0].a[0].a[0].a[0].a[0].a[0].a[0].u = U.B(k: t)
  }
}
start S
",
        &ticks(6),
    );
}

/// Scenario pokes at elements (06 ▸ Trace format: a poke reaches any
/// placed leaf): a nested array's and a record element's array's.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv191_pokes_at_elements() {
    agrees_on_every_element(
        "pokearr",
        r"game PokeArr { target: dmg, edition: 1 }
record R { a: u8 = 0, xs: i16[3] }
var rs: R[2]
var grid: u8[3][2]
var t: u8 = 0
actor H 8x8 {
  bag: u8[3] = [1, 2, 3]
  every frame { bag[2] +%= 1 }
}
scene S {
  grid2: u16[2] = [0, 0]
  spawn H(pos: (8, 8))
  every frame {
    t += 1
    rs[1].xs[2] +%= 1
  }
  loop { yield }
}
start S
",
        r#"{"ticks": 8, "keys": [], "pokes": [[3, [["vars.rs[1].xs[0]", -300], ["vars.grid[2][1]", 77], ["vars.rs[0].a", 9], ["actors.H[0].bag[1]", 200], ["scene_fields.grid2[1]", 4097]]]]}"#,
    );
}

/// F1: a poke at a union payload field that two variants name with
/// different widths lands on the first variant's field (Plan::boundary
/// takes the first field of the path, whatever its `when`), so the ROM's
/// `B.k`, a `u16`, gets one byte while the interpreter's poke_leaf sets
/// the current variant's: 4660 against 52. Outside an array and in one.
#[test]
fn rv191_poke_at_a_union_payload_field_two_variants_name() {
    agrees_on_every_element(
        "pokeunion",
        r"game PokeUnion { target: dmg, edition: 1 }
union U { A(k: u8), B(k: u16, z: u8) }
var us: U[2]
var one: U = U.B(k: 5, z: 1)
var t: u8 = 0
scene S {
  us[0] = U.B(k: 5, z: 1)
  every frame {
    t += 1
  }
}
start S
",
        r#"{"ticks": 8, "keys": [], "pokes": [[3, [["vars.us[0].k", 4660], ["vars.one.k", 4661]]]]}"#,
    );
}

/// An array inside a union's payload, and a union inside a record inside
/// an array inside a record: every element compared.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv191_arrays_in_union_payloads() {
    agrees_on_every_element(
        "unionarr",
        r"game UnionArr { target: dmg, edition: 1 }
union Bag { Empty, Some(xs: u8[3], n: u8) }
record Slot { b: Bag, w: u16 = 0 }
record Shelf { slots: Slot[2], tag: u8 = 0 }
var bag: Bag
var shelf: Shelf
var t: u8 = 0
scene S {
  every frame {
    t += 1
    if t == 2 { bag = Bag.Some(xs: [1, 2, 3], n: 4) }
    if t == 4 { shelf.slots[1].b = Bag.Some(xs: [t, t, t], n: t) }
    if t == 6 { shelf.slots[0].b = shelf.slots[1].b }
    shelf.slots[t % 2].w +%= 300
  }
}
start S
",
        &ticks(10),
    );
}
