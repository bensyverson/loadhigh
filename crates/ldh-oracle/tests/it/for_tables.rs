//! Leaf rqenYl: `for x in arr`, `for (i, x) in arr`, `for r in table` and
//! `for (k, r) in table` on the ROM (04 ▸ 3; ldh-interp lifecycle.rs ▸
//! for_loop, exec.rs ▸ for_step), each built through gbcli and compared
//! with the interpreter tick by tick. The interpreter walks the array as
//! it was when the loop began, so the lowering reads it in place only
//! where nothing can change it meanwhile, and walks a copy taken at the
//! walk's entry where something can (crates/ldh-lower/src/for_arrays.rs;
//! for_snapshots.rs).

use crate::rv114_probes::{must_agree, ticks};

/// The lowering's refusal of `source`, which must check.
fn refusal(name: &str, source: &str) -> String {
    let parses = vec![ldh_syntax::check(&format!("{name}.ldh"), source)];
    assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
    let checked = ldh_check::check(&parses);
    let errs: Vec<_> = checked
        .diagnostics
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| format!("{:?} {}", d.code, d.message))
        .collect();
    assert!(errs.is_empty(), "{name}: checker errors {errs:?}");
    match ldh_lower::lower(&checked) {
        Ok(_) => panic!("{name}: lowered, but must be refused"),
        Err(e) => e.to_string(),
    }
}

/// A table's rows, with and without the row, `break` and `continue`,
/// nested walks, and an early `return` from a `fn` (raster.ldh's
/// `segment_curve`).
const TABLE: &str = r#"game ForTable { target: dmg, edition: 1 }
record Segment { length: u16, curve: i8 }
table track: Segment (length, curve) {
  300 0
  200 -2
  150 0
  250 3
  100 0
}
var t: u8 = 0
var total: u16 = 0
var curves: i16 = 0
var picked: i8 = 0
var rows: u16 = 0
var found: u8 = 0
var pairs: u16 = 0
var stopped: u16 = 0
fn curve_at(d: u16) -> i8 {
  var acc: u16 = 0
  for s in track {
    acc += s.length
    if d < acc { return s.curve }
  }
  return 0
}
scene S {
  every frame {
    total = 0
    curves = 0
    for s in track {
      total += s.length
      curves += s.curve as i16
    }
    picked = curve_at((t as u16) * 12)
    rows = 0
    found = 0
    for (k, s) in track {
      rows = rows * 10 + (k as u16)
      if s.curve == 0 { continue }
      found += 1
    }
    pairs = 0
    for a in track {
      for b in track {
        if a.length < b.length { pairs += 1 }
      }
    }
    stopped = 0
    for s in track {
      if s.length < 160 { break }
      stopped += s.length
    }
    t += 1
  }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_for_over_a_table_agrees_with_the_interpreter() {
    must_agree("for-table", TABLE, &ticks(12));
}

/// A top-level `let` array of scalars, one past a 256-byte page (a `u16`
/// array of 130), with and without the index, and a `let` array of
/// records.
const LETS: &str = r#"game ForLets { target: dmg, edition: 1 }
record Pt { x: u8, y: i8, w: u16 }
let BYTES: u8[5] = [3, 1, 4, 1, 5]
let BIG: u16[130] = [for i in 0..130: (i as u16) * 3]
let PTS: Pt[3] = [Pt(x: 1, y: -1, w: 500), Pt(x: 2, y: -2, w: 600), Pt(x: 3, y: -3, w: 700)]
var t: u8 = 0
var s1: u16 = 0
var s2: u16 = 0
var weighted: u16 = 0
var big: u16 = 0
var big_last: u16 = 0
var px: u8 = 0
var py: i16 = 0
var pw: u16 = 0
var first_big: u8 = 0
scene S {
  every frame {
    s1 = 0
    for b in BYTES { s1 += b as u16 }
    weighted = 0
    for (i, b) in BYTES { weighted += (i as u16) * (b as u16) }
    big = 0
    for v in BIG { big += v }
    big_last = 0
    for (i, v) in BIG { if v == big_last + 3 { big_last = v } else { big_last = big_last } }
    first_big = 255
    for (i, v) in BIG {
      if v > (t as u16) * 20 { first_big = i; break }
    }
    px = 0
    py = 0
    pw = 0
    for p in PTS {
      px += p.x
      py += p.y as i16
      pw += p.w
    }
    s2 = 0
    for (i, p) in PTS { s2 += (p.w as u16) * ((i as u16) + 1) }
    t += 1
  }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_for_over_a_let_array_agrees_with_the_interpreter() {
    must_agree("for-lets", LETS, &ticks(10));
}

/// A `var` array the body only reads: a global, a record field's array
/// and a `proc`'s `inout` array,
/// written between the walks, with the index and without, scalar and
/// record elements.
const VARS: &str = r#"game ForVars { target: dmg, edition: 1 }
record Pt { x: u8, y: u8 }
record Bag { items: u8[4], pts: Pt[3] }
var g: u8[6]
var gp: Pt[3]
var bag: Bag
var t: u8 = 0
var sg: u16 = 0
var sgi: u16 = 0
var sp: u16 = 0
var sb: u16 = 0
var sbp: u16 = 0
var sproc: u16 = 0
var last: u8 = 0
proc total(inout xs: u8[4]) {
  sproc = 0
  for x in xs { sproc += x as u16 }
}
scene S {
  every frame {
    g[t % 6] = t
    gp[t % 3].x = t
    gp[t % 3].y = t * 2
    bag.items[t % 4] = t + 1
    bag.pts[t % 3].x = t
    sg = 0
    for v in g { sg += v as u16 }
    sgi = 0
    for (i, v) in g { sgi += (v as u16) * (i as u16 + 1) }
    sp = 0
    for p in gp { sp += (p.x as u16) * 3 + (p.y as u16) }
    sb = 0
    for v in bag.items { sb += v as u16 }
    sbp = 0
    for (i, p) in bag.pts { sbp += (p.x as u16) * (i as u16 + 1) }
    total(&bag.items)
    last = 0
    for (i, v) in g {
      if v == 0 { continue }
      last = i
    }
    t += 1
  }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_for_over_a_var_array_agrees_with_the_interpreter() {
    must_agree("for-vars", VARS, &ticks(14));
}

/// An array parameter (by value) walked in a `fn`, a `let` local array,
/// and a table walked from a `proc` called twice.
const PARAMS: &str = r#"game ForParams { target: dmg, edition: 1 }
record Seg { len: u8, bend: i8 }
table segs: Seg (len, bend) {
  4 1
  6 -1
  9 2
}
let FIXED: u8[4] = [7, 8, 9, 10]
var t: u8 = 0
var a: u16 = 0
var b: u16 = 0
var c: u16 = 0
var d: u8 = 0
fn sum4(xs: u8[4]) -> u16 {
  var n: u16 = 0
  for x in xs { n += x as u16 }
  return n
}
fn pick(xs: u8[4], want: u8) -> u8 {
  for (i, x) in xs {
    if x == want { return i }
  }
  return 99
}
fn local_sum(k: u8) -> u16 {
  let local: u8[4] = [k, k + 1, k + 2, k + 3]
  var n: u16 = 0
  for x in local { n += x as u16 }
  for (i, x) in local { n += (x as u16) * (i as u16) }
  return n
}
proc bend_sum(k: u8) {
  c = 0
  for (i, s) in segs {
    c += (s.len as u16) * (k as u16)
    if (i as u8) == 1 { break }
  }
}
scene S {
  every frame {
    a = sum4(FIXED)
    d = pick(FIXED, 7 + (t % 5))
    b = local_sum(t)
    bend_sum(t)
    t += 1
  }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_for_over_a_parameter_array_and_a_local_array_agrees() {
    must_agree("for-params", PARAMS, &ticks(8));
}

/// A script's local array has no computed index on the ROM (arrays.rs),
/// so a walk over one reads its copy in a static buffer (leaf q5NRsa;
/// it was refused by name).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_for_over_a_script_local_array_agrees() {
    must_agree(
        "for-script-local",
        r"game ForScriptLocal { target: dmg, edition: 1 }
var b: u16 = 0
scene S {
  every frame {
    let local: u8[4] = [1, 2, 3, 4]
    for x in local { b += x as u16 }
  }
  loop { yield }
}
start S
",
        &ticks(3),
    );
}

/// A walk whose body waits, over a table and a `let` array: the counter
/// and the item live across each wait.
const WAITS: &str = r#"game ForWaits { target: dmg, edition: 1 }
record Seg { len: u8, bend: i8 }
table segs: Seg (len, bend) {
  2 1
  3 -1
  1 2
}
let STEPS: u8[3] = [5, 6, 7]
var cur: u8 = 0
var bend: i8 = 0
var step: u8 = 0
var laps: u8 = 0
var idx: u8 = 0
scene S {
  loop {
    for (i, s) in segs {
      cur = s.len
      bend = s.bend
      idx = i as u8
      wait s.len
    }
    for st in STEPS {
      step = st
      wait 1
    }
    laps += 1
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_for_whose_body_waits_agrees_with_the_interpreter() {
    must_agree("for-waits", WAITS, &ticks(30));
}

/// The interpreter walks the array as it was when the loop began, so a
/// body that writes it walks a copy taken at the walk's entry (leaf
/// q5NRsa; these three were refused by name): written in the body,
/// through a proc, and by another trail while the body waits.
#[test]
fn a_body_that_writes_the_array_it_walks_agrees() {
    must_agree(
        "for-writes",
        r"game ForWrites { target: dmg, edition: 1 }
var a: u8[3] = [1, 2, 3]
var s: u8 = 0
scene S {
  every frame {
    for (i, x) in a {
      if i == 0 { a[2] +%= 9 }
      s +%= x
    }
  }
  loop { yield }
}
start S
",
        &ticks(4),
    );
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_body_that_writes_the_array_through_a_proc_agrees() {
    must_agree(
        "for-proc-writes",
        r"game ForProcWrites { target: dmg, edition: 1 }
var a: u8[3] = [1, 2, 3]
var s: u8 = 0
proc poke() { a[2] +%= 9 }
scene S {
  every frame {
    for x in a {
      poke()
      s +%= x
    }
  }
  loop { yield }
}
start S
",
        &ticks(4),
    );
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_waiting_body_over_a_var_array_agrees() {
    must_agree(
        "for-wait-var",
        r"game ForWaitVar { target: dmg, edition: 1 }
var a: u8[3] = [1, 2, 3]
var s: u8 = 0
scene S {
  every frame { a[1] +%= 3 }
  loop {
    for x in a {
      s +%= x
      wait 1
    }
  }
}
start S
",
        &ticks(10),
    );
}

/// A ring is walked oldest to newest by the interpreter; the ROM does
/// not walk one yet.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_for_over_a_ring_is_refused_by_name() {
    let why = refusal(
        "for-ring",
        r"game ForRing { target: dmg, edition: 1 }
var q: ring<u8, 4> = []
var s: u8 = 0
scene S {
  every frame {
    q.push(3)
    for x in q { s += x }
  }
}
start S
",
    );
    assert!(why.contains("a `for` over a ring"), "{why}");
}

/// A scene's or an actor's array field has no computed index on the ROM
/// (arrays.rs ▸ array_at), so a walk over one stops at that index, which
/// the refusal names.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_for_over_an_owners_array_field_is_refused_at_its_index() {
    let why = refusal(
        "for-owner-field",
        r"game ForOwnerField { target: dmg, edition: 1 }
var s: u16 = 0
scene S {
  hits: u8[4]
  every frame {
    for h in hits { s += h as u16 }
  }
}
start S
",
    );
    assert!(
        why.contains("a computed index into an owner's field"),
        "{why}"
    );
}

/// A table of 90 three-byte rows is 270 bytes, so rows 85 on read across
/// the 256-byte page (a record read through the table cursor since commit
/// d38bcf0c).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_for_over_a_table_across_a_page_agrees() {
    let mut rows = String::new();
    for i in 0..90 {
        rows += &format!("  {} {}\n", 1000 + i * 7, (i % 11) - 5);
    }
    let src = format!(
        r"game ForBig {{ target: dmg, edition: 1 }}
record Seg {{ length: u16, bend: i8 }}
table big: Seg (length, bend) {{
{rows}}}
var t: u8 = 0
var total: u16 = 0
var bends: i16 = 0
var last_k: u8 = 0
scene S {{
  every frame {{
    total = 0
    bends = 0
    for s in big {{
      total +%= s.length
      bends += s.bend as i16
    }}
    for (k, s) in big {{
      if s.length > 1500 + (t as u16) * 10 {{ last_k = k as u8; break }}
    }}
    t += 1
  }}
  loop {{ yield }}
}}
start S
"
    );
    must_agree("for-big", &src, &ticks(6));
}

/// A `let` array of arrays walked in a `fn`, whose row is a local array
/// (a computed index into one has a frame there), with `continue`.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_for_over_nested_arrays_in_a_fn_agrees() {
    must_agree(
        "for-grid",
        r"game ForGrid { target: dmg, edition: 1 }
let GRID: u8[3][4] = [[1, 2, 3, 4], [5, 6, 7, 8], [9, 10, 11, 12]]
var t: u8 = 0
var s: u16 = 0
var o: u16 = 0
fn grid_sum(skip: u8) -> u16 {
  var n: u16 = 0
  for row in GRID {
    for x in row {
      if x == skip { continue }
      n += x as u16
    }
  }
  return n
}
fn weighted() -> u16 {
  var n: u16 = 0
  for (i, row) in GRID {
    for (j, x) in row { n += (x as u16) * ((i as u16) + 1) * ((j as u16) + 1) }
  }
  return n
}
scene S {
  every frame {
    s = grid_sum(t + 1)
    o = weighted()
    t += 1
  }
  loop { yield }
}
start S
",
        &ticks(6),
    );
}

/// An array or table of more than 256 elements has a `u16` index, which
/// the ROM's indexing does not take (arrays.rs ▸ index_operand), so a walk
/// over one is refused by name.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_for_over_more_than_256_elements_is_refused_by_name() {
    let mut wide = String::new();
    for i in 0..260 {
        wide += &format!("  {}\n", (i * 5) % 251);
    }
    let why = refusal(
        "for-wide",
        &format!(
            r"game ForWide {{ target: dmg, edition: 1 }}
record Cell {{ v: u8 }}
table wide: Cell (v) {{
{wide}}}
var s: u16 = 0
scene S {{
  every frame {{
    for c in wide {{ s += c.v as u16 }}
  }}
}}
start S
"
        ),
    );
    assert!(why.contains("a `for` over more than 256 elements"), "{why}");
}

/// A walk the rewrite refuses is refused where it is lowered, not
/// before: one in a `proc` no code calls (round3-battle.ldh built with a
/// `for (t, f) in foes` over a `var` array in a body that waits, refused
/// until leaf q5NRsa; a walk over more than 256 rows is refused still)
/// never stops the program.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_refused_walk_in_code_nothing_reaches_does_not_refuse_the_program() {
    let mut wide = String::new();
    for i in 0..260 {
        wide += &format!("  {}\n", (i * 5) % 251);
    }
    let src = format!(
        r"game ForDead {{ target: dmg, edition: 1 }}
record Cell {{ v: u8 }}
table wide: Cell (v) {{
{wide}}}
var s: u8 = 0
proc never_called() {{
  for c in wide {{ s +%= c.v }}
}}
scene S {{
  every frame {{ s +%= 1 }}
}}
start S
"
    );
    let parses = vec![ldh_syntax::check("for-dead.ldh", &src)];
    let checked = ldh_check::check(&parses);
    let lowered = ldh_lower::lower(&checked);
    assert!(lowered.is_ok(), "{lowered:?}");
}
