//! Review rv99's probes of b60b6c85 (unions, tables, raster bands and
//! record `==` on the interpreter). Each test states the behavior the
//! design reads; a red one is a finding.

use std::collections::BTreeMap;

use ldh_interp::{Bands, Interp, RunError};
use ldh_ir::TraceRecord;

use crate::support::{check, input, parse_clean, run};

const HEAD: &str = "game T { target: dmg, edition: 1 }\n";

fn outcome(src: &str, ticks: u32) -> Result<Vec<TraceRecord>, RunError> {
    let files = parse_clean("t.ldh", &format!("{HEAD}{src}"));
    run(&files, &input(ticks, &[]))
}

fn vars(src: &str, ticks: u32) -> BTreeMap<String, i64> {
    let r = outcome(src, ticks).unwrap_or_else(|e| panic!("{e:?}\n{src}"));
    r.last().expect("a record").vars.clone()
}

fn scene(decls: &str, stmts: &str) -> String {
    format!("{decls}scene S {{\n{stmts}\n  loop {{ yield }}\n}}\nstart S\n")
}

/// The checker's error codes for `src` (after HEAD).
fn errors(src: &str) -> Vec<String> {
    let files = parse_clean("t.ldh", &format!("{HEAD}{src}"));
    let checked = check(&files);
    checked
        .diagnostics
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| d.code.name().to_owned())
        .collect()
}

// ---- unions ---------------------------------------------------------

/// Variants declared out of name order, in unions declared out of name
/// order: construction, `match`, `is`, a stored array element and a
/// payload default agree.
#[test]
fn variant_numbering_agrees_when_declaration_order_is_not_name_order() {
    let src = scene(
        "union Zed { Mm(n: u8), Bb, Aa(k: u8 = 4) }\nunion Abc { Yy, Xx(z: Zed) }\n\
var arr: Zed[3] = [.Aa(), .Bb, .Mm(n: 7)]\nvar w: Abc = .Xx(z: .Aa(k: 9))\n\
var n: u16 = 0\nvar isb: bool = false\nvar ism: bool = false\n\
fn code(z: Zed) -> u16 {\n  match z {\n    .Mm(n) => { return 100 + n }\n    \
.Bb => { return 2 }\n    .Aa(k) => { return 10 + k }\n  }\n}\n",
        "  n = code(arr[0]) * 1000 + code(arr[1]) * 100 + code(arr[2])\n  \
isb = arr[1] is .Bb\n  ism = arr[2] is Zed.Mm\n  \
if let .Xx(.Aa(k)) = w {\n    n = n + (k as u16)\n  }",
    );
    let v = vars(&src, 1);
    // 14*1000 + 2*100 + 107 + 9
    assert_eq!([v["n"], v["isb"], v["ism"]], [14316, 1, 1], "{v:?}");
}

/// A union place with no initializer starts as its first variant in
/// declaration order (question 526 as built), even when that variant's
/// name sorts last.
#[test]
fn a_blank_union_starts_as_the_first_declared_variant_not_the_first_by_name() {
    let src = scene(
        "union M { Zz(level: u8), Aa }\nvar blank: M\nvar first: bool = false\n",
        "  first = blank is .Zz",
    );
    assert_eq!(vars(&src, 1)["first"], 1);
}

/// Two unions of one shape are two types: one is never accepted where
/// the other is expected.
#[test]
fn a_union_of_one_type_is_refused_where_another_of_the_same_shape_is_expected() {
    let src = scene(
        "union A { X, Y }\nunion B { X, Y }\nvar a: A = .X\nvar b: B = .Y\n",
        "  b = a",
    );
    let e = errors(&src);
    assert!(!e.is_empty(), "the checker accepts `b = a` across unions");
}

/// A payload default is evaluated at each construction that leaves its
/// field out; a default that is a top-level `let` reads it.
#[test]
fn a_payload_default_naming_a_let_is_read_at_construction() {
    let src = scene(
        "let BASE: u8 = 6\nunion Act { F(p: u8 = BASE), G }\nvar n: u8 = 0\n",
        "  let a: Act = .F()\n  if let .F(p) = a {\n    n = p\n  }",
    );
    assert_eq!(vars(&src, 1)["n"], 6);
}

/// What the checker says of a payload default that reads a `var`: if it
/// accepts it, the default must be read at construction (as 03's record
/// defaults read), not at power-on. This probe records which.
#[test]
fn a_payload_default_reading_a_var_is_refused_or_read_at_construction() {
    let decls = "var lvl: u8 = 5\nunion Act { F(p: u8 = lvl), G }\nvar n: u8 = 0\n";
    let stmts = "  lvl = 9\n  let a: Act = .F()\n  if let .F(p) = a {\n    n = p\n  }";
    let src = scene(decls, stmts);
    if errors(&src).is_empty() {
        assert_eq!(vars(&src, 1)["n"], 9);
    }
}

// ---- self-holding types ------------------------------------------------

/// A record holding an array of another record that holds an optional
/// reference to an actor whose kind holds the first record: finite, legal.
#[test]
fn a_record_cycle_through_an_actor_reference_is_not_refused() {
    let src = scene(
        "record A { bs: B[2], n: u8 }\nrecord B { k: K?, m: u8 }\n\
actor K 8x8 {\n  a: A = A(bs: [B(k: none, m: 1), B(k: none, m: 2)], n: 3)\n  loop { yield }\n}\n\
var top: A = A(bs: [B(k: none, m: 4), B(k: none, m: 5)], n: 6)\nvar n: u8 = 0\n",
        "  spawn K\n  top.bs[0].k = K\n  n = top.bs[1].m + K.a.bs[0].m",
    );
    assert_eq!(vars(&src, 1)["n"], 6);
}

/// A union whose variant holds an actor reference to a kind holding the
/// union: finite, legal.
#[test]
fn a_union_cycle_through_an_actor_reference_is_not_refused() {
    let src = scene(
        "union U { A(k: K?), B }\nactor K 8x8 {\n  u: U = .B\n  loop { yield }\n}\n\
var u: U = .B\nvar ok: bool = false\n",
        "  spawn K\n  u = .A(k: K)\n  K.u = u\n  ok = K.u is .A",
    );
    assert_eq!(vars(&src, 1)["ok"], 1);
}

/// A record that holds another twice (a diamond, no cycle) is legal.
#[test]
fn a_record_holding_one_record_twice_is_not_refused() {
    let src = scene(
        "record P { x: u8 }\nunion W { One(p: P), Two(a: P, b: P) }\n\
record Q { a: P, b: P, w: W }\nvar q: Q = Q(a: P(x: 1), b: P(x: 2), w: .Two(a: P(x: 3), b: P(x: 4)))\n\
var n: u8 = 0\n",
        "  n = q.a.x + q.b.x",
    );
    assert_eq!(vars(&src, 1)["n"], 3);
}

/// A self-holding union used only as a local (no Storage built for it):
/// the interpreter must stop typed, never overflow.
#[test]
fn a_self_holding_union_in_a_local_is_a_typed_stop_or_runs() {
    let src = scene(
        "union U { A(x: U), B }\nvar n: u8 = 0\n",
        "  let u: U = .A(x: .A(x: .B))\n  if let .A(.A(_)) = u {\n    n = 1\n  }",
    );
    // The checker now refuses the type itself (D-TYPE-HOLDS-ITSELF, leaf
    // 3XJtOF), so the program never reaches the interpreter.
    assert_eq!(errors(&src), ["D-TYPE-HOLDS-ITSELF"]);
}

// ---- record == ---------------------------------------------------------

/// A record holding a union is not comparable (03 ▸ Records: `==` when
/// every field is comparable, a union compared with `is`): the checker
/// refuses `==` on it, rather than the interpreter stopping.
#[test]
fn record_equality_with_a_union_field_is_refused_by_the_checker() {
    let src = scene(
        "union M { On, Off }\nrecord R { m: M, n: u8 }\n\
var p: R = R(m: .On, n: 1)\nvar q: R = R(m: .On, n: 1)\nvar b: bool = false\n",
        "  b = p == q",
    );
    let e = errors(&src);
    if e.is_empty() {
        // Accepted: then it must at least run, not stop.
        let r = outcome(&src, 1).map(|r| r.last().unwrap().vars["b"]);
        panic!("the checker accepts it; the interpreter gives {r:?}");
    }
}

/// An actor reference in a record compares by identity: two references to
/// one actor are equal, references to two actors with equal fields differ.
#[test]
fn record_equality_compares_actor_references_by_identity_not_by_fields() {
    let src = scene(
        "actor K 8x8 {\n  h: u8 = 1\n  loop { yield }\n}\npool ks: K[2]\n\
record R { k: K? }\nvar same: bool = false\nvar other: bool = true\n",
        "  spawn K in ks\n  spawn K in ks\n  yield\n  \
let a = R(k: ks[0])\n  let b = R(k: ks[0])\n  let c = R(k: ks[1])\n  \
same = a == b\n  other = a == c",
    );
    let v = vars(&src, 3);
    assert_eq!([v["same"], v["other"]], [1, 0], "{v:?}");
}

/// A reference to a killed actor compares as it reads now, alone or inside
/// a record: a dead reference equals none (rulings ▸ Eighty-seventh round
/// 6, "dead equals none"). Inside a record it compared slot and
/// generation (03 Revision 184), so `a.k == b.k` was true and `a == b`
/// false.
#[test]
fn a_dead_reference_compares_the_same_alone_and_inside_a_record() {
    let src = scene(
        "actor K 8x8 {\n  loop { yield }\n}\npool ks: K[2]\n\
record R { k: K? }\nvar alone: bool = false\nvar whole: bool = false\n",
        "  spawn K in ks\n  yield\n  let a = R(k: ks[0])\n  let b = R(k: none)\n  \
for e in ks {\n    kill e\n  }\n  yield\n  alone = a.k == b.k\n  whole = a == b",
    );
    let v = vars(&src, 4);
    assert_eq!([v["alone"], v["whole"]], [1, 1], "{v:?}");
}

/// Two dead references, to two actors, equal each other as they equal
/// none (rulings ▸ Eighty-seventh round 6); a live one differs from a dead
/// one.
#[test]
fn two_dead_references_inside_records_are_equal_and_a_live_one_is_not() {
    let src = scene(
        "actor K 8x8 {\n  loop { yield }\n}\npool ks: K[3]\n\
record R { k: K?, n: u8 }\nvar dead: bool = false\nvar live: bool = true\n",
        "  spawn K in ks\n  spawn K in ks\n  spawn K in ks\n  yield\n  \
let a = R(k: ks[0], n: 1)\n  let b = R(k: ks[1], n: 1)\n  let c = R(k: ks[2], n: 1)\n  \
if let x = a.k {\n    kill x\n  }\n  if let y = b.k {\n    kill y\n  }\n  yield\n  \
dead = a == b\n  live = a == c",
    );
    let v = vars(&src, 4);
    assert_eq!([v["dead"], v["live"]], [1, 0], "{v:?}");
}

// ---- tables -----------------------------------------------------------

/// Two tables of one record: each row value reads its own table, and the
/// pair binder of the second table is its own index.
#[test]
fn two_tables_of_one_record_keep_their_rows_apart() {
    let src = scene(
        "record R { a: u8, b: u8 }\ntable t1: R (b, a) {\n  P: 1 2\n  Q: 3 4\n}\n\
table t2: R (a, b) {\n  X: 50 60\n  Y: 70 80\n  Z: 90 99\n}\n\
var n: u16 = 0\nvar ks: u16 = 0\n",
        "  n = (t1.Q.a as u16) * 1000 + (t2.Z.b as u16)\n  \
for (k, r) in t2 {\n    ks = ks * 10 + (k as u16) + 1\n    if k == t2.Y {\n      n = n + (r.a as u16) * 0\n    }\n  }",
    );
    let v = vars(&src, 1);
    // t1.Q is (b: 3, a: 4): a = 4.
    assert_eq!([v["n"], v["ks"]], [4099, 123], "{v:?}");
}

/// A row value of one table is refused where another table's row is
/// expected.
#[test]
fn a_row_of_one_table_is_refused_as_an_index_of_another() {
    let src = scene(
        "record R { a: u8 }\ntable t1: R (a) {\n  P: 1\n}\ntable t2: R (a) {\n  X: 5\n  Y: 6\n}\n\
var r: t1.Row = .P\nvar n: u8 = 0\n",
        "  n = t2[r].a",
    );
    assert!(!errors(&src).is_empty(), "t2[t1.Row] is accepted");
}

/// Rows of equal content are still two rows: `==` on rows compares the
/// rows, not their records; `==` on their records compares content.
#[test]
fn rows_compare_as_rows_and_their_records_by_content() {
    let src = scene(
        "record R { a: u8 }\ntable t: R (a) {\n  P: 1\n  Q: 1\n}\n\
var rows: bool = true\nvar recs: bool = false\n",
        "  rows = t.P == t.Q\n  let x: R = t.P\n  let y: R = t.Q\n  recs = x == y",
    );
    let v = vars(&src, 1);
    assert_eq!([v["rows"], v["recs"]], [0, 1], "{v:?}");
}

/// A `.member` cell in a column out of field order fills its field.
#[test]
fn member_and_record_cells_fill_their_fields() {
    let src = scene(
        "enum E { a, b, c }\nrecord R { e: E, i: u8, n: u8 }\n\
table t: R (n, e, i) {\n  P: 4 .c 7\n  Q: 5 .b 8\n}\nvar n: u16 = 0\n",
        "  n = (t.P.e as u16) * 1000 + (t.Q.e as u16) * 100 + (t.P.i as u16) * 10 + (t.Q.n as u16)",
    );
    assert_eq!(vars(&src, 1)["n"], 2000 + 100 + 70 + 5);
}

// ---- raster bands -------------------------------------------------------

fn bands_after(src: &str, ticks: u32) -> Result<Vec<Bands>, RunError> {
    let files = parse_clean("t.ldh", &format!("{HEAD}{src}"));
    let checked = check(&files);
    let mut interp = Interp::new(&checked)?;
    let mut out = Vec::new();
    for _ in 0..ticks {
        interp.tick(&[])?;
        out.push(interp.bands().clone());
    }
    Ok(out)
}

/// A band's value is `fn`-pure (04 §7): `rand` in a band is refused,
/// since filling it per line would advance the stream per line.
#[test]
fn rand_in_a_band_is_refused() {
    let src = "raster r scroll.x {\n  lines 0..4: rand(0, 3)\n}\n\
scene S {\n  raster r\n  loop { yield }\n}\nstart S\n";
    assert!(
        !errors(src).is_empty(),
        "the checker accepts rand in a band"
    );
}

/// `line` is the scanline: the first line of a band is its `from`, and
/// its last is `to - 1` (01's `lines 0..16`, `16..48`, `48..144` tile the
/// screen).
#[test]
fn a_band_covers_from_to_one_before_to_with_line_the_scanline() {
    let src = "raster r scroll.x {\n  lines 0..1: 200\n  lines 1..3: line\n  lines 143..144: line\n}\n\
scene S {\n  raster r\n  loop { yield }\n}\nstart S\n";
    let b = &bands_after(src, 1).unwrap()[0];
    assert_eq!(b.scroll_x[0], Some(200));
    assert_eq!(b.scroll_x[1..3], [Some(1), Some(2)]);
    assert_eq!(b.scroll_x[3], None);
    assert_eq!(b.scroll_x[143], Some(143));
}

/// A band past the screen's last line is refused (rulings ▸ Eighty-eighth
/// round 1, questions 426 and 528), so the interpreter's fill never meets
/// one: raster.rs ▸ fill still drops a line past the screen, unreachable.
/// Until then it was evaluated and dropped, which this probe ran.
#[test]
fn a_band_past_the_screen_is_refused() {
    let src = "raster r scroll.x {\n  lines 140..255: line\n}\n\
scene S {\n  raster r\n  loop { yield }\n}\nstart S\n";
    assert_eq!(errors(src), ["D-LITERAL-RANGE"]);
}

/// A band reads the state the tick left: a write in phase 3 of the same
/// tick shows in that tick's bands, a `wait` in the scene does not hide it.
#[test]
fn a_band_reads_the_ticks_writes_before_the_fill() {
    let src = "var t: u8 = 0\nraster r scroll.y {\n  lines 0..1: t\n}\n\
scene S {\n  raster r\n  t = 7\n  wait 2\n  t = 8\n  loop { yield }\n}\nstart S\n";
    let all = bands_after(src, 4).unwrap();
    let got: Vec<_> = all.iter().map(|b| b.scroll_y[0]).collect();
    assert_eq!(got[0], Some(7));
    assert_eq!(got[3], Some(8), "{got:?}");
}

/// A record with an optional number field: `==` of a none and a present
/// field is false, two nones equal, if the checker accepts the record.
#[test]
fn record_equality_with_an_optional_number_field() {
    let src = scene(
        "record R { h: u8?, n: u8 }\nvar b: bool = true\nvar c: bool = false\n",
        "  let p = R(h: none, n: 1)\n  let q = R(h: 3, n: 1)\n  let r = R(h: none, n: 1)\n  \
b = p == q\n  c = p == r",
    );
    if errors(&src).is_empty() {
        let v = vars(&src, 1);
        assert_eq!([v["b"], v["c"]], [0, 1], "{v:?}");
    }
}

/// Scenes and rasters declared out of name order: each scene fills its
/// own bands (the walk's scene index and the typed AST's lists agree).
#[test]
fn bands_follow_the_current_scene_when_declarations_are_out_of_name_order() {
    let src = "raster zr scroll.x {\n  lines 0..1: 11\n}\nraster ar scroll.x {\n  lines 0..1: 22\n}\n\
scene Zz {\n  raster ar\n  yield\n  goto Aa\n}\nscene Aa {\n  raster zr\n  loop { yield }\n}\nstart Zz\n";
    let all = bands_after(src, 5).unwrap();
    assert_eq!(all[0].scroll_x[0], Some(22));
    assert_eq!(all[4].scroll_x[0], Some(11));
}

/// A record whose nested record holds a union: `==` on the outer record
/// is accepted by the checker and stops the interpreter.
#[test]
fn record_equality_through_a_nested_union_field_is_refused_by_the_checker() {
    let src = scene(
        "union M { On, Off }\nrecord In { m: M }\nrecord R { i: In, n: u8 }\n\
var p: R = R(i: In(m: .On), n: 1)\nvar q: R = R(i: In(m: .Off), n: 1)\nvar b: bool = false\n",
        "  b = p != q",
    );
    let e = errors(&src);
    if e.is_empty() {
        let r = outcome(&src, 1).map(|r| r.last().unwrap().vars["b"]);
        panic!("the checker accepts it; the interpreter gives {r:?}");
    }
}
