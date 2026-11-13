//! The hard line on mixed-type arithmetic (rulings ▸ Fifty-second round 1
//! to 4 and 8, question 384; 04 §6 ▸ Revision 83; the plan's "The rule, as
//! ruled", project/2026-11-11-hard-line-plan.md): two numbers that meet in
//! an operator are one type, and the result is that type.

use ldh_diag::{Code, Diagnostic};

use super::shadow::until_cut_over;

fn checked(src: &str) -> Vec<Diagnostic> {
    let p = ldh_syntax::check("t.ldh", src);
    assert!(p.errors().is_empty(), "{src}\n{:?}", p.errors());
    ldh_check::check(&[p]).diagnostics
}

const DECLS: &str = "var n: u8 = 0
var m: u8 = 0
var w: u16 = 0
var s: i8 = 0
var h: i16 = 0
var t: u32 = 0
var big: i32 = 0
var f: fx = 0
var p: px = 0
var pos: v2 = (0, 0)
var vel: vel2 = (0, 0)
var d: Dir = .up
";

fn in_proc(body: &str) -> String {
    format!("{DECLS}proc go() {{\n{body}}}\n")
}

/// Each diagnostic of `body` in a proc as `CODE: message | remedy`.
fn all(body: &str) -> Vec<String> {
    checked(&in_proc(body))
        .iter()
        .map(|d| {
            format!(
                "{}: {} | {}",
                d.code.name(),
                d.message,
                d.remedy.clone().unwrap_or_default()
            )
        })
        .collect()
}

fn clean(body: &str) {
    assert_eq!(all(body), Vec::<String>::new(), "{body}");
}

fn one(body: &str, want: &str) {
    assert_eq!(all(body), [want], "{body}");
}

// ---- 1. Same type in, same type out ---------------------------------------

#[test]
fn a_u8_difference_and_product_are_u8() {
    clean("  let a: u8 = n - m\n  let b: u8 = n * m\n");
}

#[test]
fn a_wrapping_operator_keeps_the_operands_type() {
    clean("  let a: u8 = n -% m\n  let b: u8 = n *% m\n  let c: u8 = n +% m\n");
}

#[test]
fn a_literal_its_partner_cannot_hold_is_out_of_range() {
    one(
        "  let a = n + 256\n",
        "D-LITERAL-RANGE: 256 does not fit u8 (max 255) in an operand of + | use u16, or a smaller value",
    );
}

// ---- 2. Two integer types are an error ------------------------------------

#[test]
fn one_signedness_widens_the_narrower_side() {
    one(
        "  let a = n + w\n",
        "D-MIXED-TYPES: n + w mixes u8 n with u16 w; two numbers that meet are one type | write (n as u16) + w",
    );
    one(
        "  let a = w - n\n",
        "D-MIXED-TYPES: w - n mixes u16 w with u8 n; two numbers that meet are one type | write w - (n as u16)",
    );
}

#[test]
fn mixed_signedness_casts_both_sides_to_a_signed_type_holding_both() {
    one(
        "  let a = n - s\n",
        "D-MIXED-TYPES: n - s mixes u8 n with i8 s; two numbers that meet are one type | write (n as i16) - (s as i16)",
    );
    one(
        "  let a = w + s\n",
        "D-MIXED-TYPES: w + s mixes u16 w with i8 s; two numbers that meet are one type | write (w as i32) + (s as i32)",
    );
    // `i16` holds a `u8`, so only the `u8` side is cast.
    one(
        "  let a = h * n\n",
        "D-MIXED-TYPES: h * n mixes i16 h with u8 n; two numbers that meet are one type | write h * (n as i16)",
    );
}

#[test]
fn a_u32_with_a_signed_type_converts_the_u32_side_checked() {
    one(
        "  let a = t - h\n",
        "D-MIXED-TYPES: t - h mixes u32 t with i16 h; two numbers that meet are one type | write (t as i32) - (h as i32) (interpreter-checked)",
    );
}

/// A lossless cast is written on a compound operand's leaves (review rv34's
/// suspected item, leaf `saTHJQ`): `((n * 2) as u16)` kept the `u8`
/// product, which stops the interpreter for n >= 128 where the old rows
/// gave w + 2n.
#[test]
fn a_compound_operand_is_cast_on_its_leaves_in_the_remedy() {
    one(
        "  let a = (n + 1) + w\n",
        "D-MIXED-TYPES: (n + 1) + w mixes u8 (n + 1) with u16 w; two numbers that meet are one type | write ((n as u16) + 1) + w",
    );
    one(
        "  let a = w + n * 2\n",
        "D-MIXED-TYPES: w + n * 2 mixes u16 w with u8 n * 2; two numbers that meet are one type | write w + (n as u16) * 2",
    );
}

#[test]
fn bitwise_saturating_and_wrapping_operators_take_one_type() {
    let got = all("  let a = n & s\n  let b = n +| w\n  let c = n +% w\n");
    let codes: Vec<&str> = got.iter().map(|d| &d[..d.find(':').unwrap()]).collect();
    assert_eq!(codes, ["D-MIXED-TYPES"; 3], "{got:#?}");
}

#[test]
fn a_ranges_bounds_take_one_type() {
    one(
        "  for i in n..w {\n    n = 1\n  }\n",
        "D-MIXED-TYPES: n..w mixes u8 n with u16 w; two numbers that meet are one type | write (n as u16)..w",
    );
}

// ---- 3. An integer with fx or px needs a written cast ---------------------

#[test]
fn an_integer_beside_fixed_point_needs_its_cast_at_every_width() {
    one(
        "  f = f * s\n",
        "D-MIXED-TYPES: f * s mixes fx f with i8 s; two numbers that meet are one type | write f * (s as fx)",
    );
    one(
        "  f = f + n\n",
        "D-MIXED-TYPES: f + n mixes fx f with u8 n; two numbers that meet are one type | write f + (n as fx) (interpreter-checked), or use px",
    );
    one(
        "  p = p + h\n",
        "D-MIXED-TYPES: p + h mixes px p with i16 h; two numbers that meet are one type | write p + (h as px)",
    );
}

#[test]
fn a_fixed_point_literal_beside_an_integer_is_mixed() {
    one(
        "  let a = s * 0.5\n",
        "D-MIXED-TYPES: s * 0.5 mixes i8 s with fx 0.5; two numbers that meet are one type | write (s as fx) * 0.5",
    );
}

#[test]
fn an_integer_compared_with_fixed_point_is_mixed() {
    one(
        "  let a = s < f\n",
        "D-MIXED-TYPES: s < f mixes i8 s with fx f; two numbers that meet are one type | write (s as fx) < f",
    );
}

#[test]
fn an_integer_scales_a_vector_only_through_its_cast() {
    one(
        "  vel = vel * n\n",
        // No `, or use px`: a px scalar makes a v2 (review rv34).
        "D-MIXED-TYPES: vel * n mixes vel2 vel with u8 n; two numbers that meet are one type | write vel * (n as fx) (interpreter-checked)",
    );
}

/// Question 402 (a): `Dir` is a unit `v2`, so its scalar follows the `v2`
/// row.
#[test]
fn a_dir_times_an_integer_needs_the_cast_to_px() {
    one(
        "  pos = pos + d * n\n",
        "D-MIXED-TYPES: d * n mixes Dir d with u8 n; two numbers that meet are one type | write d * (n as px)",
    );
    clean("  pos = pos + d * 16\n  pos = pos + d * f\n");
}

// ---- 4. fx with px is px --------------------------------------------------

#[test]
fn fx_with_px_is_px() {
    clean("  p = p + f\n  pos = pos + vel\n  let m2 = min(f, p)\n  p = m2\n");
}

// ---- 5. Integers compare by exact value -----------------------------------

#[test]
fn two_integer_types_compare_by_value() {
    clean("  let a = s < n\n  let b = t == big\n  let c = w != s\n");
}

// ---- 6. min, max, clamp and rand take one type ----------------------------

#[test]
fn min_max_clamp_and_rand_take_one_type() {
    let got = all("  let a = max(n, w)\n  let b = clamp(n, 0, w)\n  let c = rand(n, w)\n");
    let codes: Vec<&str> = got.iter().map(|d| &d[..d.find(':').unwrap()]).collect();
    assert_eq!(codes, ["D-MIXED-TYPES"; 3], "{got:#?}");
    assert_eq!(
        got[0],
        "D-MIXED-TYPES: max(n, w) mixes u8 n with u16 w; two numbers that meet are one type | write max((n as u16), w)"
    );
}

#[test]
fn a_builtins_literal_adapts_and_is_range_checked() {
    clean("  let a: u8 = max(n, 3)\n  let b: u16 = clamp(w, 0, 300)\n");
    one(
        "  let a = max(n, 300)\n",
        "D-LITERAL-RANGE: 300 does not fit u8 (max 255) in an argument of max | use u16, or a smaller value",
    );
}

// ---- 7. x op= e is x = x op e ---------------------------------------------

/// A narrower integer into a wider place's compound assignment widens
/// (rulings ▸ Sixty-fourth round 1; 04 Revision 107): `w += n` is clean
/// under the elaborator, and today's checker still calls it mixed until the
/// cut-over. Into a narrower place, and an integer beside `px`, stay mixed.
#[test]
fn a_compound_assignment_of_another_integer_type_is_mixed() {
    assert_eq!(
        all("  w += n\n"),
        until_cut_over(
            vec![
                "D-MIXED-TYPES: w += n mixes u16 w with u8 n; two numbers that meet are one type | write w += n as u16".to_owned()
            ],
            vec![]
        )
    );
    one(
        "  n -= w\n",
        "D-MIXED-TYPES: n -= w mixes u8 n with u16 w; two numbers that meet are one type | write n -= w as u8 (interpreter-checked)",
    );
    one(
        "  p += s\n",
        "D-MIXED-TYPES: p += s mixes px p with i8 s; two numbers that meet are one type | write p += s as px",
    );
}

#[test]
fn a_compound_assignment_whose_result_is_not_the_places_type_is_the_core_forms_code() {
    // `f += p` is `f = f + p`, so its code is the core form's at the store
    // (rulings ▸ Sixty-seventh round 2); it was D-MIXED-TYPES.
    one(
        "  f += p\n",
        "D-NARROWING: f += p gives px, and f is an fx | write f += p as fx (interpreter-checked)",
    );
    one(
        "  vel += pos\n",
        "D-TYPE-MISMATCH: vel += pos gives v2, and vel is a vel2 | add a vel2 to vel, or make vel a v2",
    );
}

#[test]
fn compound_assignments_of_one_type_are_clean() {
    clean("  n -= m\n  w += 300\n  p += f\n  pos += vel\n  n -|= m\n  n +%= m\n");
}

// ---- 8. An untyped top-level let is its literal at each use ---------------

#[test]
fn an_untyped_top_level_let_adapts_at_each_use() {
    let src = format!(
        "let SPEED = 2\nlet BIG = 300\n{DECLS}proc go() {{\n  let a = s + SPEED\n  let b = n + SPEED\n  let c: u8 = BIG\n}}\n"
    );
    let got: Vec<String> = checked(&src)
        .iter()
        .map(|d| format!("{}: {}", d.code.name(), d.message))
        .collect();
    assert_eq!(got, ["D-LITERAL-RANGE: BIG does not fit u8 (max 255) in c"]);
}

#[test]
fn a_typed_top_level_let_is_pinned() {
    let src = format!("let K: u8 = 2\n{DECLS}proc go() {{\n  let a = s + K\n}}\n");
    let codes: Vec<Code> = checked(&src).iter().map(|d| d.code).collect();
    assert_eq!(codes, [Code::MixedTypes]);
}

// ---- literal-only locals: a step gives the local's type back ---------------

#[test]
fn a_literal_only_locals_step_keeps_its_literal_type() {
    clean("  var k = 0\n  k = k - 1\n  let z: u8 = k\n");
    clean("  var k = 1\n  k = k * 2\n  let z: u8 = k\n");
}

#[test]
fn a_steps_literal_still_counts_toward_the_locals_type() {
    one(
        "  var k = 0\n  k = k + 300\n  let z: u8 = k\n",
        "D-NARROWING: assigning u16 (k) to u8 local z loses bits | write as u8 (interpreter-checked) or as! u8 (wraps); clamp first if it may be out of range: min(k, 255) as u8",
    );
}

// ---- question 401: a typed constant whose folded value overflows ----------

#[test]
fn a_typed_constant_whose_folded_value_overflows_is_out_of_range() {
    let src = "let A: u8 = 200\nlet B: u8 = A + A\n";
    let got: Vec<String> = checked(src)
        .iter()
        .map(|d| format!("{}: {}", d.code.name(), d.message))
        .collect();
    assert_eq!(
        got,
        ["D-LITERAL-RANGE: A + A does not fit u8 (max 255) in let B"]
    );
}
