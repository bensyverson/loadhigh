//! Checker gaps, unit 5 (project/2026-11-10-checker-gap-audit.md; leaf
//! `Migi0K`): tuples against `v2` and `vel2` and an unannotated tuple
//! (rulings ▸ Forty-third round 4), a local from a bare literal (03 ▸
//! Inference), `rand` with no expected type, and the binders of a range and
//! of a pair `for (i, x) in arr`.

fn all(src: &str) -> Vec<String> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    let parses = [parse];
    ldh_check::check(&parses)
        .diagnostics
        .iter()
        .map(|d| {
            format!(
                "{}: {} | {}",
                d.code.name(),
                d.message,
                d.remedy.as_deref().unwrap_or("")
            )
        })
        .collect()
}

/// A record array, a byte array and a value of each common type.
const DECLS: &str = "record Foe { name: text, hp: u8 }
var foes: Foe[4]
var xs: u8[4]
var g: bool = false
var n: u8 = 0
var w: u16 = 0
actor Ball 8x8 {
  yield
}
";

fn with(body: &str) -> String {
    format!("{DECLS}{body}")
}

fn clean(src: &str) {
    assert_eq!(all(src), Vec::<String>::new(), "{src}");
}

/// Exactly one diagnostic, starting with `starts`.
fn one(src: &str, starts: &str) {
    let got = all(src);
    assert_eq!(got.len(), 1, "{src}\n{got:#?}");
    assert!(got[0].starts_with(starts), "{src}\n{got:#?}");
}

#[test]
fn the_declarations_check_clean() {
    clean(&with(""));
}

// ---- tuples (rulings ▸ Forty-third round 4) --------------------------------

#[test]
fn a_tuple_takes_a_v2_or_vel2_from_its_context() {
    clean(&with(
        "record R { at: v2 }\nproc go(to: v2, by: vel2) {\n  let a: v2 = to\n}\nactor Hero 8x8 {\n  let p: v2 = (1, 2)\n  let v: vel2 = (1.5, -0.5)\n  pos = (8, 16)\n  pos += (1, 0)\n  let r = R(at: (3, 4))\n  go((1, 2), (0.5, 0))\n  yield\n}\nproc s() {\n  spawn Ball(pos: (8, 8))\n}\n",
    ));
}

#[test]
fn a_tuple_where_a_number_is_expected_is_a_mismatch() {
    one(
        &with("proc p() {\n  let k: u8 = (1, 2)\n}\n"),
        "D-TYPE-MISMATCH: expected u8 in local k, found a tuple ((1, 2)) | write a value of u8",
    );
}

#[test]
fn an_unannotated_tuple_needs_an_annotation() {
    one(
        &with("proc p() {\n  let q = (1, 2)\n  let b: bool = q.x\n}\n"),
        "D-ANNOTATION-NEEDED: the type of q is not known here: (1, 2) needs an expected type | write the type: let q: v2 = (1, 2) or let q: vel2 = (1, 2)",
    );
    one(
        &with("proc p() {\n  var q = ((1, 2))\n}\n"),
        "D-ANNOTATION-NEEDED: the type of q is not known here",
    );
}

#[test]
fn a_tuple_in_arithmetic_is_left_untyped() {
    clean(&with(
        "actor Hero 8x8 {\n  let at: v2 = pos + (4, -8)\n  spawn Ball(pos: pos - (0, 16))\n  yield\n}\n",
    ));
}

#[test]
fn a_component_out_of_range_is_the_literal_range_code() {
    one(
        &with("proc p() {\n  let v: vel2 = (200, 0)\n}\n"),
        "D-LITERAL-RANGE: 200 does not fit fx (max 127.996) in x of (200, 0)",
    );
}

#[test]
fn a_component_of_another_type_is_a_mismatch_in_each_context() {
    for body in [
        "proc p() {\n  let a: v2 = (true, 1)\n}\n",
        "record R { at: v2 }\nproc p() {\n  let r = R(at: (1, true))\n}\n",
        "proc go(to: v2) {\n  let a: v2 = to\n}\nproc p() {\n  go((true, 0))\n}\n",
        "proc p() {\n  spawn Ball(pos: (8, true))\n}\n",
        "actor Hero 8x8 {\n  pos = (true, 1)\n  yield\n}\n",
        "actor Hero 8x8 {\n  pos += (0, true)\n  yield\n}\n",
    ] {
        one(&with(body), "D-TYPE-MISMATCH: expected px in component ");
    }
}

#[test]
fn a_vel2_component_is_fx() {
    one(
        &with("proc p() {\n  let v: vel2 = (0, g)\n}\n"),
        "D-TYPE-MISMATCH: expected fx in component y of (0, g), found bool (g)",
    );
}

// ---- a local from a bare literal (03 ▸ Inference) ---------------------------

#[test]
fn a_literal_local_takes_the_literal_default() {
    one(
        &with("proc p() {\n  var x = 0\n  x = 1\n  let b: bool = x\n}\n"),
        "D-TYPE-MISMATCH: expected bool in local b, found u8 (x)",
    );
    one(
        &with("proc p() {\n  let x = 3\n  g = x\n}\n"),
        "D-TYPE-MISMATCH: expected bool in var g, found u8 (x)",
    );
    one(
        &with("proc p() {\n  var f = 0.5\n  f = 1.25\n  g = f\n}\n"),
        "D-TYPE-MISMATCH: expected bool in var g, found fx (f)",
    );
}

#[test]
fn a_literal_local_passes_where_its_default_fits() {
    clean(&with(
        "proc p() {\n  var x = 0\n  x = 7\n  n = x\n  w = x\n  x += 1\n  x -= 1\n  n = xs[x]\n  var k = 0\n  k += 2\n  n = k\n}\n",
    ));
}

/// 03 ▸ Inference: `var x = 0; x = 300` makes `x: u16`, at the declaration.
#[test]
fn a_wider_literal_assigned_promotes_the_local() {
    one(
        &with("proc p() {\n  var x = 0\n  w = x\n  x = 300\n  n = x\n}\n"),
        "D-NARROWING: assigning u16 (x) to u8 var n loses bits",
    );
}

/// A fixed-point local given a literal `fx` does not hold is a `px`.
#[test]
fn a_wider_fixed_literal_promotes_to_px() {
    one(
        &with("proc p() {\n  var f = 0.5\n  f = 200.0\n  let k: fx = f\n}\n"),
        "D-NARROWING: assigning px (f) to fx local k loses bits",
    );
}

/// Question 201 (rulings ▸ Forty-sixth round 6): a use never promotes a
/// literal-only local; it is its type at every use. This pinned the four
/// uses clean, untyped, before the ruling. Under the hard line (rulings ▸
/// Fifty-second round 3) the `u8` beside `0.5` is D-MIXED-TYPES.
#[test]
fn a_literal_local_is_its_type_against_another_number_type() {
    let got = all(&with(
        "proc p() {\n  let r = rand(0, 1)\n  let z: i8 = r\n  var x = 0\n  let i: foes.Index = x\n  let v: fx = x * 0.5\n  let m = -x\n  x = 2\n}\n",
    ));
    let codes: Vec<&str> = got.iter().map(|d| d.split(':').next().unwrap()).collect();
    assert_eq!(
        codes,
        [
            "D-NARROWING",
            "D-TYPE-MISMATCH",
            "D-MIXED-TYPES",
            "D-NEGATE-UNSIGNED"
        ],
        "{got:#?}"
    );
}

/// 03 ▸ Inference: compound assignment never changes the inferred type.
#[test]
fn a_compound_assignment_keeps_the_default() {
    clean(&with("proc p() {\n  var x = 0\n  x -= 1\n  n = x\n}\n"));
}

/// Rulings ▸ Forty-sixth round 5 to 7 (questions 200 to 202): a negative
/// or wider initializer takes the smallest type holding it, a typed value
/// assigned promotes the local, and a fixed-point literal does not, so each
/// is typed; these stayed untyped, and checked clean, before the ruling.
/// `&x` against `inout x: u8` types the local as an assignment of a `u8`
/// does (rulings ▸ Forty-eighth round 1, question 210; it was untyped, and
/// `g = e` clean).
#[test]
fn a_negative_wider_or_typed_write_types_the_local() {
    let got = all(&with(
        "proc bump(v: u16) {\n  w = v\n}\nproc twice(inout x: u8) {\n  x = 2\n}\nproc p() {\n  var a = -1\n  g = a\n  var b = 300\n  g = b\n  var c = 0\n  c = w\n  g = c\n  var d = 0\n  d = 1.5\n  g = d\n  var e = 0\n  twice(&e)\n  g = e\n}\n",
    ));
    let found: Vec<&str> = got.iter().map(|d| d.split(" | ").next().unwrap()).collect();
    assert_eq!(
        found,
        [
            "D-TYPE-MISMATCH: expected bool in var g, found i8 (a)",
            "D-TYPE-MISMATCH: expected bool in var g, found u16 (b)",
            // Since leaf `RZoSi3` (rulings ▸ Forty-ninth round 1).
            "W-WIDENED-LOCAL: c is inferred as u16, not the u8 its literals give, because of c = w at :22",
            "D-TYPE-MISMATCH: expected bool in var g, found u16 (c)",
            // Since leaf `6BdOqA` (question 213): the fixed-point write.
            "D-TYPE-MISMATCH: expected u8 in local d, found fx (1.5)",
            "D-TYPE-MISMATCH: expected bool in var g, found u8 (d)",
            "D-TYPE-MISMATCH: expected bool in var g, found u8 (e)",
        ]
    );
}

// ---- rand ---------------------------------------------------------------------

/// Rulings ▸ Thirty-third round 2: two bare literals with no context are
/// typed as a bare literal is.
#[test]
fn rand_on_two_literals_types_its_local_as_a_literal() {
    one(
        &with("proc p() {\n  let r = rand(0, 3)\n  g = r\n}\n"),
        "D-TYPE-MISMATCH: expected bool in var g, found u8 (r)",
    );
    // A negative or wider range takes the smallest type holding it
    // (question 200); both were untyped before.
    let got = all(&with(
        "proc p() {\n  let dx = rand(-1, 1)\n  let big = rand(0, 300)\n  g = dx\n  g = big\n}\n",
    ));
    assert_eq!(got.len(), 2, "{got:#?}");
    assert!(got[0].contains("found i8 (dx)"), "{got:#?}");
    assert!(got[1].contains("found u16 (big)"), "{got:#?}");
}

// ---- binders --------------------------------------------------------------------

#[test]
fn a_range_binder_takes_its_bounds_type() {
    one(
        &with("proc p() {\n  for i in 0..4 { g = i }\n}\n"),
        "D-TYPE-MISMATCH: expected bool in var g, found u8 (i)",
    );
    one(
        &with("proc p() {\n  for i in 0..w { g = i }\n}\n"),
        "D-TYPE-MISMATCH: expected bool in var g, found u16 (i)",
    );
    one(
        &with("proc p() {\n  let k: foes.Index = 2\n  for i in 0..=k { g = i }\n}\n"),
        "D-TYPE-MISMATCH: expected bool in var g, found u8 (i)",
    );
}

#[test]
fn a_range_binder_passes_where_its_type_fits() {
    clean(&with(
        "proc p() {\n  for i in 0..4 { n = xs[i] }\n  for i in 0..256 { n = i }\n  for i in 1..=n { w = i }\n  for i in 0..300 { w = i }\n}\n",
    ));
}

#[test]
fn a_pair_binder_is_the_typed_index_and_the_row() {
    one(
        &with("proc p() {\n  for (i, f) in foes { g = i }\n}\n"),
        "D-TYPE-MISMATCH: expected bool in var g, found foes.Index (i)",
    );
    one(
        &with("proc p() {\n  for (i, f) in foes { g = f }\n}\n"),
        "D-TYPE-MISMATCH: expected bool in var g, found Foe (f)",
    );
    clean(&with(
        "proc hit(t: foes.Index) {\n  foes[t].hp = 0\n}\nproc p() {\n  for (i, f) in foes {\n    n = foes[i].hp\n    let j: foes.Index = i\n    hit(i)\n    n = f.hp\n  }\n}\n",
    ));
}

/// The row of an array with no typed index, and over a byte array the
/// index a `u8` (rulings ▸ Forty-sixth round 8, question 203; it was
/// untyped, and `g = i` clean, before the ruling). Since rulings ▸
/// Forty-eighth round 25 the index over a top-level array is its typed
/// index, `xs.Index`, not a plain `u8`.
#[test]
fn a_pair_binder_over_a_byte_array() {
    one(
        &with("proc p() {\n  for (i, x) in xs { g = x }\n}\n"),
        "D-TYPE-MISMATCH: expected bool in var g, found u8 (x)",
    );
    one(
        &with("proc p() {\n  for (i, x) in xs { g = i }\n}\n"),
        "D-TYPE-MISMATCH: expected bool in var g, found xs.Index (i)",
    );
}
