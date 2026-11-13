//! Review rv36's probes of commits 57e0765, 7022827 and b28bce7 (fixes for
//! reviews rv33 and rv34 on the hard line, and the help brought onto it). A
//! probe marked `#[ignore = "rv36 F<n>"]` asserts the correct behavior and
//! fails today; the rest pin what was checked and found sound.

use ldh_diag::Diagnostic;

use crate::shadow::CORE_TYPING;

fn checked(src: &str) -> Vec<Diagnostic> {
    let p = ldh_syntax::check("t.ldh", src);
    assert!(p.errors().is_empty(), "{src}\n{:?}", p.errors());
    ldh_check::check(&[p]).diagnostics
}

const DECLS: &str = "var n: u8 = 0
var m: u8 = 0
var w: u16 = 0
var s: i8 = 0
var f: fx = 0
var p: px = 0
var pos: v2 = (0, 0)
var vel: vel2 = (0, 0)
var d: Dir = Dir.up
";

fn in_proc(body: &str) -> String {
    format!("{DECLS}proc go() {{\n{body}}}\n")
}

/// The error codes of `body`, in order.
fn codes(body: &str) -> Vec<&'static str> {
    checked(&in_proc(body))
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| d.code.name())
        .collect()
}

/// The one diagnostic's remedy.
fn remedy(body: &str) -> String {
    let d = checked(&in_proc(body));
    assert_eq!(d.len(), 1, "{body}: {d:?}");
    d[0].remedy.clone().unwrap_or_default()
}

// ---- F1: a fixed-point literal beside fx or px is never range-checked ------

/// 04 §6's literal row: a literal its typed partner cannot hold is
/// D-LITERAL-RANGE, and a comparison's other side is a context; `f + 200`
/// and `let x: fx = 200.0` are refused, `f + 200.0` is not, and the
/// interpreter stops on it with Unsupported("a fixed-point literal for an
/// integer place") (ldh-interp tests/it/rv36).
#[test]
fn f1_a_fixed_point_literal_beside_fx_that_fx_cannot_hold_is_refused() {
    for body in [
        "  let a = f + 200.0\n",
        "  f += 200.0\n",
        "  f = f + 128.0\n",
        "  let a = f * 1000.0\n",
        "  if f < 200.0 { }\n",
        "  let a = max(f, 200.0)\n",
        "  let a = p + 40000.0\n",
    ] {
        assert_eq!(codes(body), ["D-LITERAL-RANGE"], "{body}");
    }
}

#[test]
fn f1_pins_the_integer_literal_and_the_place_forms_that_are_refused() {
    for body in [
        "  let a = f + 200\n",
        "  f += 200\n",
        "  let x: fx = 200.0\n",
        "  f = 200.0\n",
    ] {
        assert_eq!(codes(body), ["D-LITERAL-RANGE"], "{body}");
    }
    for body in ["  let a = f + 127.99609375\n", "  let a = f - 127.5\n"] {
        assert_eq!(codes(body), Vec::<&str>::new(), "{body}");
    }
}

// ---- F2: a fixed-point literal-only local's compound step ------------------

/// 03 ▸ Inference, Revision 89: a compound assignment of literals is a step,
/// exactly its plain form; `var k = 1.5; k = k + 200` is D-LITERAL-RANGE,
/// while `k += 200` checks clean, keeps `k` an `fx`, and the run stores
/// 201.5 wrapped to -54.5 (ldh-interp tests/it/rv36).
#[test]
fn f2_a_fixed_point_local_stepped_past_fx_by_a_compound_is_refused_as_its_plain_form() {
    let plain = codes("  var k = 1.5\n  k = k + 200\n  let b: fx = k\n");
    assert_eq!(plain, ["D-LITERAL-RANGE"]);
    for body in [
        "  var k = 1.5\n  k += 200\n  let b: fx = k\n",
        "  var k = 0.5\n  k *= 1000\n  let b: fx = k\n",
    ] {
        assert_eq!(codes(body), plain, "{body}");
    }
}

#[test]
fn f2_pins_the_integer_local_whose_compound_and_plain_steps_agree() {
    for (compound, plain) in [
        (
            "  var k = 0\n  k += 300\n  let b: u8 = k\n",
            "  var k = 0\n  k = k + 300\n  let b: u8 = k\n",
        ),
        (
            "  var k = 0\n  k += 70000\n  let b: u16 = k\n",
            "  var k = 0\n  k = k + 70000\n  let b: u16 = k\n",
        ),
        (
            "  var k = 0\n  k -= 1\n  let b: i8 = k\n",
            "  var k = 0\n  k = k - 1\n  let b: i8 = k\n",
        ),
    ] {
        assert_eq!(codes(compound), codes(plain), "{compound}");
    }
}

// ---- F3: a v2 into a vel2 place --------------------------------------------

/// `vel += pos` is D-MIXED-TYPES (04 Revision 85: a `v2` into a `vel2`, "no
/// `as` converts a vector"), but `vel = vel + pos`, `vel = pos` and
/// `vel = vel * p` check clean (mismatch.rs ▸ `(V2, Vel2) | (Vel2, V2) =>
/// None`), and the run keeps each `px` component's low bits: `vel = pos`
/// with `pos.x` 200 makes `vel.x` -56 (ldh-interp tests/it/rv36).
#[test]
fn f3_a_v2_into_a_vel2_place_is_refused_in_plain_assignment_as_in_compound() {
    for body in [
        "  vel = pos\n",
        "  vel = vel + pos\n",
        "  vel = vel * p\n",
        "  vel = vel / p\n",
        "  vel = d * f\n",
        "  let a: vel2 = vel * p\n",
    ] {
        assert_ne!(codes(body), Vec::<&str>::new(), "{body}");
    }
}

#[test]
fn f3_pins_the_compound_forms_that_are_refused_and_the_widening_that_is_legal() {
    // A v2 stored into a vel2 is the core form's D-TYPE-MISMATCH (rulings ▸
    // Sixty-seventh round 2); these were D-MIXED-TYPES.
    for body in ["  vel += pos\n", "  vel *= p\n", "  vel /= p\n"] {
        assert_eq!(codes(body), ["D-TYPE-MISMATCH"], "{body}");
    }
    for body in ["  pos = vel\n", "  pos += vel\n", "  pos = pos + vel\n"] {
        assert_eq!(codes(body), Vec::<&str>::new(), "{body}");
    }
}

// ---- F4: a Dir under + and - -------------------------------------------------

/// 03 ▸ Enums: `Dir` "converts to a unit `v2` in arithmetic"; under `*` it
/// does (`d * 2` is a `v2`), but under `+` and `-` the checker types it
/// nothing, so `let a: bool = pos + d` checks clean, `vel += d` passes where
/// `vel += pos` is refused, and `d + 1` passes where `pos + 1` is
/// D-TYPE-MISMATCH (rv34 F5's rule). The interpreter stops on `pos + d`
/// with Unsupported("operands the checker should refuse").
#[test]
fn f4_a_dir_under_plus_and_minus_is_a_unit_v2_or_refused() {
    for body in [
        "  let a: bool = pos + d\n",
        "  let a: bool = vel + d\n",
        "  let a: bool = d - pos\n",
        "  let a: bool = d + d\n",
        "  vel += d\n",
        "  let a = d + 1\n",
        "  let a = d + n\n",
    ] {
        assert_ne!(codes(body), Vec::<&str>::new(), "{body}");
    }
}

#[test]
fn f4_pins_dir_under_times_and_the_vector_with_scalar_rule() {
    assert_eq!(codes("  let a: bool = d * 2\n"), ["D-TYPE-MISMATCH"]);
    assert_eq!(codes("  let a: bool = pos + vel\n"), ["D-TYPE-MISMATCH"]);
    assert_eq!(codes("  let a = pos + 1\n"), ["D-TYPE-MISMATCH"]);
    assert_eq!(codes("  vel += pos\n"), ["D-TYPE-MISMATCH"]);
}

// ---- F5: the compound remedy casts a compound operand whole ------------------

/// 04 Revision 87 (rv34's suspected item): a cast that loses nothing goes on
/// a compound operand's leaves, `w - (n as u16) * 2`, since
/// `((n * 2) as u16)` keeps the `u8` product, which stops for n >= 128.
/// The plain form follows it; the compound form, `x op= e` being exactly
/// `x = x op e`, still offers the whole cast.
/// A narrower integer widens into a compound assignment's wider place
/// (rulings ▸ Sixty-fourth round 1; 04 Revision 107), so `w += n * 2` and
/// `w += n + m` are clean under the elaborator; today's checker refuses
/// them, with the remedy pinned here, until the cut-over.
#[test]
fn f5_a_compound_remedy_casts_the_leaves_of_a_nested_operand() {
    for (body, today) in [
        ("  w += n * 2\n", "write w += (n as u16) * 2"),
        ("  w += n + m\n", "write w += (n as u16) + (m as u16)"),
    ] {
        if CORE_TYPING {
            assert_eq!(codes(body), Vec::<&str>::new(), "{body}");
        } else {
            assert_eq!(remedy(body), today);
        }
    }
    assert_eq!(remedy("  p += n * 2\n"), "write p += (n as px) * 2");
}

/// `w += n` widens under the elaborator (rulings ▸ Sixty-fourth round 1).
#[test]
fn f5_pins_the_plain_remedy_on_the_leaves() {
    assert_eq!(remedy("  let a = w - n * 2\n"), "write w - (n as u16) * 2");
    if CORE_TYPING {
        assert_eq!(codes("  w += n\n"), Vec::<&str>::new());
    } else {
        assert_eq!(remedy("  w += n\n"), "write w += n as u16");
    }
}

// ---- F6: a compound remedy that casts a fixed-point literal to an integer ----

/// `n += 0.5` offers `n += 0.5 as u8`, which checks clean and adds 0: the
/// remedy changes the statement's meaning. The plain form's remedy,
/// `(n as fx) + 0.5 (interpreter-checked), or use px`, keeps the half.
#[test]
fn f6_a_compound_remedy_does_not_cast_a_fixed_point_literal_to_an_integer() {
    for body in ["  n += 0.5\n", "  n +%= 1.5\n", "  var k = 0\n  k += 0.5\n"] {
        let r = remedy(body);
        assert!(!r.contains(" as u8"), "{body}: {r}");
    }
}

// ---- F7: a vector compound remedy under * and / ------------------------------

/// `vel *= p` gives a `v2`; the remedy `add a vel2 to vel, or make vel a v2`
/// names an addition for a product. `vel *= p as fx` keeps `vel` a `vel2`
/// and checks clean.
#[test]
fn f7_a_vector_remedy_under_times_does_not_say_add() {
    for body in ["  vel *= p\n", "  vel /= p\n"] {
        let r = remedy(body);
        assert!(!r.starts_with("add "), "{body}: {r}");
    }
}

#[test]
fn f7_pins_that_the_scalar_cast_checks_clean() {
    assert_eq!(codes("  vel *= p as fx\n"), Vec::<&str>::new());
    assert_eq!(
        remedy("  vel += pos\n"),
        "add a vel2 to vel, or make vel a v2"
    );
}

// ---- F8: the aim recipe's prose -------------------------------------------------

/// crates/ldh-help/text/recipes/aim.md: "0 -% 14 wraps to minus 14". On
/// literals alone an operation is exact (04 §6), so `0 -% 14` is -14 and
/// refused in a `u8`; only the example's typed `0 -% SPREAD` wraps.
#[test]
fn f8_pins_that_a_wrap_of_two_literals_into_a_u8_is_refused() {
    assert_eq!(codes("  n = 0 -% 14\n"), ["D-LITERAL-RANGE"]);
    assert_eq!(codes("  n = 0 -% m\n"), Vec::<&str>::new());
}

/// SUSPECTED, beside F8: `rotated`'s angle is a `u8` (04 §6 ▸ Byte angles),
/// yet a literal it cannot hold passes; the interpreter does not run
/// `rotated` yet.
#[test]
fn s1_a_literal_angle_rotated_cannot_hold_is_refused() {
    for body in [
        "  let r = rotated(vel, 300)\n",
        "  let r = rotated(vel, -14)\n",
        "  let r = rotated(vel, 0 -% 14)\n",
    ] {
        assert_eq!(codes(body), ["D-LITERAL-RANGE"], "{body}");
    }
}

// ---- F9: an operand `if` whose values have no one type ---------------------------

/// 57e0765 judges such an `if` value by value straight into a place
/// (`n = if c { w } else { n }` is D-NARROWING), but as an operand it is
/// Unknown and passes any operator: a `u8` with a `u16`, a literal the
/// partner cannot hold. The compound form refuses the literal (rv34 F3) and
/// the plain form does not. The run stops with Unsupported, or wraps 3 + 300
/// to 47 with no debug check (ldh-interp tests/it/rv36).
#[test]
fn f9_an_operand_if_with_no_one_type_is_judged() {
    for body in [
        "  n = n + (if n > 0 { w } else { m })\n",
        "  let a = w + (if n > 0 { s } else { n })\n",
        "  n += if n > 0 { w } else { n }\n",
        "  n = n + (if n > 0 { 1 } else { 300 })\n",
        "  let a = max(n, if n > 0 { 1 } else { 300 })\n",
        "  if n < (if n > 0 { 1 } else { 300 }) { }\n",
    ] {
        assert_ne!(codes(body), Vec::<&str>::new(), "{body}");
    }
}

#[test]
fn f9_pins_the_place_and_compound_literal_forms_that_are_judged() {
    assert_eq!(codes("  n = if n > 0 { w } else { n }\n"), ["D-NARROWING"]);
    assert_eq!(
        codes("  n += if n > 0 { 300 } else { 1 }\n"),
        ["D-LITERAL-RANGE"]
    );
}

// ---- What was checked and found sound -------------------------------------------

#[test]
fn compound_and_plain_agree_on_literals_at_integer_edges() {
    for (compound, plain) in [
        ("  n += 255\n", "  n = n + 255\n"),
        ("  n += 256\n", "  n = n + 256\n"),
        ("  n += 0x100\n", "  n = n + 0x100\n"),
        ("  s -= 128\n", "  s = s - 128\n"),
        ("  s += -129\n", "  s = s + -129\n"),
        ("  n *= -1\n", "  n = n * -1\n"),
        ("  n &= 256\n", "  n = n & 256\n"),
        ("  n ^= ~300\n", "  n = n ^ ~300\n"),
        ("  n &= ~1\n", "  n = n & ~1\n"),
        ("  s &= ~0x7F\n", "  s = s & ~0x7F\n"),
        ("  n +%= 300\n", "  n = n +% 300\n"),
        ("  n +|= 300\n", "  n = n +| 300\n"),
        ("  n <<= 8\n", "  n = n << 8\n"),
        ("  w *= 65536\n", "  w = w * 65536\n"),
        ("  f += 128\n", "  f = f + 128\n"),
        ("  p += 40000\n", "  p = p + 40000\n"),
        ("  pos *= n\n", "  pos = pos * n\n"),
    ] {
        assert_eq!(codes(compound), codes(plain), "{compound}");
    }
}

#[test]
fn hex_and_signed_minimum_literals_beside_i8() {
    assert_eq!(codes("  s = s + 0x80\n"), ["D-LITERAL-RANGE"]);
    assert_eq!(codes("  s = s + -0x80\n"), Vec::<&str>::new());
    assert_eq!(codes("  s = -128 + s\n"), Vec::<&str>::new());
    assert_eq!(codes("  s = s & 0xFF\n"), ["D-LITERAL-RANGE"]);
}
