//! Rulings ▸ Forty-sixth round, the types (leaf `nEpixS`): a literal-only
//! local's type and what promotes it (questions 200 to 202), the binders
//! of a range and a pair (question 203), a tuple's type from an operand
//! (question 204), and an actor's `anim` (question 190).

use ldh_diag::Diagnostic;

fn checked(src: &str) -> Vec<Diagnostic> {
    let p = ldh_syntax::check("t.ldh", src);
    assert!(p.errors().is_empty(), "{src}\n{:?}", p.errors());
    ldh_check::check(&[p])
        .diagnostics
        .into_iter()
        // D-CHECKER-GAP stays filtered for
        // anim_set_to_none_compared_or_read_through_a_protocol_checks_clean: `anim` through a
        // protocol has no sprite, so no type, which part 12 ▸ What this retires leaves open.
        // These tests ask about the other codes.
        .filter(|d| d.code != ldh_diag::Code::CheckerGap)
        .collect::<Vec<_>>()
}

/// Each diagnostic as `CODE: message :line`.
fn all(src: &str) -> Vec<String> {
    checked(src)
        .iter()
        .map(|d| format!("{}: {} :{}", d.code.name(), d.message, d.primary.line))
        .collect()
}

/// No diagnostic but W-WIDENED-LOCAL, the warning a promotion these tests
/// pin draws since leaf `RZoSi3` (rulings ▸ Forty-ninth round 1;
/// round49_widening.rs tests it).
fn clean(src: &str) {
    let got: Vec<String> = all(src)
        .into_iter()
        .filter(|d| !d.starts_with("W-WIDENED-LOCAL"))
        .collect();
    assert_eq!(got, Vec::<String>::new(), "{src}");
}

/// Values of the common types, then a proc whose body is `body`.
fn body(body: &str) -> String {
    format!(
        "var g: bool = false\nvar n: u8 = 0\nvar w: u16 = 0\nvar s: i8 = 0\nvar xs: u8[4]\nproc p() {{\n{body}}}\n"
    )
}

// ---- question 200: the smallest type holding every literal -----------------

#[test]
fn a_negative_initializer_makes_a_signed_local() {
    assert_eq!(
        all(&body("  var d = -1\n  g = d\n")),
        vec!["D-TYPE-MISMATCH: expected bool in var g, found i8 (d) :8"]
    );
}

#[test]
fn a_wider_initializer_makes_a_wider_local() {
    assert_eq!(
        all(&body("  var big = 300\n  n = big\n")),
        vec!["D-NARROWING: assigning u16 (big) to u8 var n loses bits :8"]
    );
}

#[test]
fn a_negative_literal_assigned_makes_the_local_signed() {
    assert_eq!(
        all(&body("  var x = 0\n  x = -1\n  n = x\n  s = x\n")),
        vec!["D-NARROWING: assigning i8 (x) to u8 var n loses bits :9"]
    );
    assert_eq!(
        all(&body("  var x = 200\n  x = -1\n  s = x\n")),
        vec!["D-NARROWING: assigning i16 (x) to i8 var s loses bits :9"]
    );
}

#[test]
fn a_rand_of_a_negative_or_wider_range_takes_the_smallest_type() {
    assert_eq!(
        all(&body(
            "  let dx = rand(-1, 1)\n  let big = rand(0, 300)\n  g = dx\n  g = big\n"
        )),
        vec![
            "D-TYPE-MISMATCH: expected bool in var g, found i8 (dx) :9",
            "D-TYPE-MISMATCH: expected bool in var g, found u16 (big) :10",
        ]
    );
}

#[test]
fn locals_whose_type_holds_every_literal_check_clean() {
    clean(&body(
        "  var d = -1\n  s = d\n  var big = 300\n  w = big\n  var x = 0\n  x = 7\n  n = x\n",
    ));
}

// ---- question 201: a typed value promotes, a use never does ----------------

#[test]
fn a_use_as_a_value_does_not_promote_the_local() {
    assert_eq!(
        all(&body("  let r = rand(0, 1)\n  let z: i8 = r\n")),
        vec!["D-NARROWING: assigning u8 (r) to i8 local z loses bits :8"]
    );
    assert_eq!(
        all(&body("  var x = 0\n  let m = -x\n  x = 2\n")),
        vec!["D-NEGATE-UNSIGNED: -x negates an unsigned u8; write the widening out :8"]
    );
}

#[test]
fn an_assignment_of_a_typed_value_promotes_the_local() {
    // Each promotion also draws W-WIDENED-LOCAL since leaf `RZoSi3`
    // (rulings ▸ Forty-ninth round 1).
    assert_eq!(
        all(&body("  var c = 0\n  c = w\n  n = c\n")),
        vec![
            "W-WIDENED-LOCAL: c is inferred as u16, not the u8 its literals give, because of c = w at :8 :7",
            "D-NARROWING: assigning u16 (c) to u8 var n loses bits :9"
        ]
    );
    assert_eq!(
        all(&body("  var c = 0\n  c = s\n  g = c\n")),
        // `0` and an `i8` fit an `i8` (03 ▸ Inference: the value and the
        // literals); this said `i16`, the join with u8's whole range
        // (review rv20 F1).
        vec![
            "W-WIDENED-LOCAL: c is inferred as i8, not the u8 its literals give, because of c = s at :8 :7",
            "D-TYPE-MISMATCH: expected bool in var g, found i8 (c) :9"
        ]
    );
}

#[test]
fn a_typed_value_that_fits_keeps_the_local_and_checks_clean() {
    // This program read `c` (`n = c`) before `c = w` widened it, and was
    // clean; rulings ▸ Forty-eighth round 19 (question 211) refuses that
    // use, so the reads now follow the widening assignment.
    clean(&body(
        "  var c = 0\n  c = n\n  c = w\n  n = c as u8\n  w = c\n",
    ));
}

#[test]
fn a_local_passed_inout_is_typed_by_the_parameter() {
    // Question 210 left `&x` untyped; rulings ▸ Forty-eighth round 1 types
    // it as an assignment of the parameter's type, so `g = e` with `g:
    // bool` is now the mismatch it is for any `u8`.
    assert_eq!(
        all(&format!(
            "proc twice(inout x: u8) {{\n  x = 2\n}}\n{}",
            body("  var e = 0\n  twice(&e)\n  g = e\n")
        )),
        vec!["D-TYPE-MISMATCH: expected bool in var g, found u8 (e) :12"]
    );
}

// ---- question 202: no promotion across kinds -------------------------------

/// The local stays a `u8`, and the assignment is the mismatch a
/// fixed-point value into any integer place is (question 213, rulings ▸
/// Forty-seventh round 12; it was silent before leaf `6BdOqA`).
#[test]
fn a_fixed_point_literal_does_not_promote_an_integer_local() {
    assert_eq!(
        all(&body("  var speed = 0\n  speed = 1.5\n  g = speed\n")),
        vec![
            "D-TYPE-MISMATCH: expected u8 in local speed, found fx (1.5) :8",
            "D-TYPE-MISMATCH: expected bool in var g, found u8 (speed) :9"
        ]
    );
}

#[test]
fn a_fixed_point_local_takes_a_fixed_point_value() {
    clean(&body(
        "  var speed = 0.0\n  speed = 1.5\n  var v: fx = 0\n  v = 1.5\n",
    ));
}

// ---- question 203: binders --------------------------------------------------

#[test]
fn a_literal_range_binder_takes_the_smallest_type() {
    assert_eq!(
        all(&body(
            "  for i in 0..300 {\n    n = i\n  }\n  for j in -2..2 {\n    g = j\n  }\n"
        )),
        vec![
            "D-NARROWING: assigning u16 (i) to u8 var n loses bits :8",
            "D-TYPE-MISMATCH: expected bool in var g, found i8 (j) :11",
        ]
    );
}

#[test]
fn a_pair_binders_index_over_a_byte_array_is_its_index() {
    // Was a plain `u8`; rulings ▸ Forty-eighth round 25 gives every
    // top-level array `arr.Index`, and a pair binder over one that type.
    assert_eq!(
        all(&body("  for (i, x) in xs {\n    g = i\n  }\n")),
        vec!["D-TYPE-MISMATCH: expected bool in var g, found xs.Index (i) :8"]
    );
    clean(&body(
        "  for (i, x) in xs {\n    n = i\n    xs[i] = x\n  }\n",
    ));
}

// ---- question 190: an actor's anim ------------------------------------------

const HERO: &str = "sprite hero 8x8 (stand, walk1, walk2) {\n  walk: [walk1, walk2]\n  idle: [stand]\n}\nsprite foe 8x8 (blob) {\n  wob: [blob]\n}\nvar g: bool = false\nprotocol Drawn { hp: u8 }\n";

#[test]
fn an_actors_anim_is_an_animation_of_its_kinds_sprite() {
    // A frame, or another sprite's animation, where the anim is set. (A
    // read of the optional into a wrong place is silent, as any optional
    // found where a value is expected is, mismatch.rs.)
    assert_eq!(
        all(&format!(
            "{HERO}actor Hero: Drawn 8x8 sprite hero {{\n  hp: u8 = 1\n  every frame {{\n    self.anim = walk1\n  }}\n}}\nproc set(h: Hero) {{\n  h.anim = foe.wob\n}}\n"
        )),
        vec![
            "D-TYPE-MISMATCH: expected animation of hero? in field self.anim, found frame of hero (walk1) :13",
            "D-TYPE-MISMATCH: expected animation of hero? in field h.anim, found animation of foe (foe.wob) :17",
        ]
    );
}

#[test]
fn anim_set_to_none_compared_or_read_through_a_protocol_checks_clean() {
    clean(&format!(
        "{HERO}actor Hero: Drawn 8x8 sprite hero {{\n  hp: u8 = 1\n  every frame {{\n    if anim == walk {{ anim none }}\n    if self.anim == none {{ anim walk }}\n    self.anim = idle\n  }}\n}}\nproc stop(h: Hero, d: Drawn) {{\n  h.anim = none\n  h.anim = hero.walk\n  d.anim = none\n  g = d.anim == hero.walk\n}}\n"
    ));
}

// ---- question 204: an operand gives a tuple its type ------------------------

/// An actor whose script is `script`, beside a `v2` and a `vel2` global.
fn actor(script: &str) -> String {
    format!(
        "var at: v2 = (0, 0)\nvar sp: vel2 = (0, 0)\nvar g: bool = false\nactor Hero 8x8 {{\n{script}  yield\n}}\n"
    )
}

/// The tuple's components are checked as a `v2`'s or `vel2`'s; the sum's
/// own type is not built yet (vector arithmetic is untyped).
#[test]
fn a_tuple_beside_a_v2_takes_its_type() {
    assert_eq!(
        all(&actor("  let q: v2 = pos + (4, true)\n")),
        vec!["D-TYPE-MISMATCH: expected px in component y of (4, true), found bool (true) :5"]
    );
    assert_eq!(
        all(&actor("  sp = sp - (200, 0)\n")),
        vec!["D-LITERAL-RANGE: 200 does not fit fx (max 127.996) in x of (200, 0) :5"]
    );
}

#[test]
fn a_tuple_of_other_than_two_components_where_a_v2_is_expected_is_a_mismatch() {
    assert_eq!(
        all(&actor("  let q: v2 = (1, 2, 3)\n  at = pos + (1, 2, 3)\n")),
        vec![
            "D-TYPE-MISMATCH: expected v2 in local q, found a tuple ((1, 2, 3)) :5",
            "D-TYPE-MISMATCH: expected v2 in operand of +, found a tuple ((1, 2, 3)) :6",
        ]
    );
}

#[test]
fn a_destructured_tuple_literal_is_two_locals() {
    // Rulings ▸ Forty-sixth round 11 made this D-ANNOTATION-NEEDED, since
    // an annotation could make it a `v2`; Forty-eighth round 3 (question
    // 216) makes a destructured tuple several locals and no tuple, so with
    // no written type `a` and `b` are two `u8` locals.
    let src = actor("  let (a, b) = (1, 2)\n  let c: bool = b\n");
    assert_eq!(
        all(&src),
        vec!["D-TYPE-MISMATCH: expected bool in local c, found u8 (b) :6"]
    );
}

#[test]
fn tuples_beside_a_v2_or_vel2_check_clean() {
    clean(&actor(
        "  at = pos + (4, -8)\n  at = at - (0, 16)\n  sp = sp + (0.5, -1)\n  pos += (1, 0)\n  let (a, b): v2 = (1, 2)\n  let _ = 3\n",
    ));
}
