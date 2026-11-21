//! The elaborator's second judge, `operands` (design part 12 ▸ Typing,
//! judge 2), over core_elab.rs's probe: each row of 04 §6, each refusal,
//! literal folding, the unary operators, and a side typed from its
//! partner. Messages are today's checker's (binary.rs, mixed_types.rs,
//! operator_rows.rs, arith_refusals.rs, constant_ops.rs).

use ldh_check::core_lang::debug::{Probe, ProbeWant};

use super::core_elab::run;

/// Declarations past core_elab.rs's DECLS.
const MORE: &str = "var d: Dir = .up\nvar t: u32 = 0\nvar s32: i32 = 0\nvar ws: ring<u8, 4>\n";

fn probe(value: &str, want: ProbeWant) -> Probe {
    run(&format!("{MORE}let probe = {value}"), want)
}

/// The typed expression, asserting no diagnostic or defect.
fn clean(value: &str) -> String {
    let p = probe(value, ProbeWant::Nothing);
    assert!(p.diags.is_empty(), "{value}: {:?}", p.diags);
    assert!(p.defects.is_empty(), "{value}: {:?}", p.defects);
    p.expr
}

/// The value's one diagnostic, asserting it is Unknown.
fn refused(value: &str) -> String {
    let p = probe(value, ProbeWant::Nothing);
    assert!(p.defects.is_empty(), "{value}: {:?}", p.defects);
    assert_eq!(p.expr, "<unknown>", "{value}");
    assert_eq!(p.diags.len(), 1, "{value}: {:?}", p.diags);
    p.diags[0].clone()
}

/// `var probe: <ty> = <value>`, clean.
fn into(ty: &str, value: &str) -> String {
    let p = run(
        &format!("{MORE}var probe: {ty} = {value}"),
        ProbeWant::Declared,
    );
    assert!(p.diags.is_empty(), "{value}: {:?}", p.diags);
    assert!(p.defects.is_empty(), "{value}: {:?}", p.defects);
    p.expr
}

#[test]
fn one_integer_type_is_that_type_and_a_literal_adapts() {
    assert_eq!(clean("b + b"), "(b + b : u8): u8");
    assert_eq!(clean("b * 2"), "(b * 2u8 : u8): u8");
    assert_eq!(clean("2 * b"), "(2u8 * b : u8): u8");
    assert_eq!(clean("w -% 1"), "(w -% 1u16 : u16): u16");
    assert_eq!(clean("b -| 3"), "(b -| 3u8 : u8): u8");
    assert_eq!(clean("b == 3"), "(b == 3u8 : u8): bool");
    // A typed index or row is its integer.
    assert_eq!(clean("ix + 1"), "(index_int<u8>(ix) + 1u8 : u8): u8");
}

#[test]
fn a_literal_its_typed_partner_cannot_hold_is_d_literal_range() {
    assert_eq!(
        refused("b + 256"),
        "D-LITERAL-RANGE [256] 256 does not fit u8 (max 255) in an operand of + | use u16 for an operand of +, or write a value up to 255"
    );
    assert_eq!(
        refused("s < 200"),
        "D-LITERAL-RANGE [200] 200 does not fit i8 (max 127) in a comparison with s | use i16 for a comparison with s, or write a value up to 127"
    );
    assert_eq!(
        refused("f + 200"),
        "D-LITERAL-RANGE [200] 200 does not fit fx (max 127.996) in an operand of + | use px for an operand of +, or write a value from -128 to 127.996"
    );
}

#[test]
fn two_integer_types_compare_by_exact_value() {
    assert_eq!(clean("s < b"), "(s < b : i8 with u8): bool");
    assert_eq!(clean("w != b"), "(w != b : u16 with u8): bool");
}

#[test]
fn two_integer_types_under_any_other_operator_are_d_mixed_types() {
    assert_eq!(
        refused("b + w"),
        "D-MIXED-TYPES [b + w] b + w mixes u8 b with u16 w; two numbers that meet are one type | write (b as u16) + w fix: (b as u16) + w"
    );
    assert_eq!(
        refused("b - s"),
        "D-MIXED-TYPES [b - s] b - s mixes u8 b with i8 s; two numbers that meet are one type | write (b as i16) - (s as i16) fix: (b as i16) - (s as i16)"
    );
    assert_eq!(
        refused("t - s16"),
        "D-MIXED-TYPES [t - s16] t - s16 mixes u32 t with i16 s16; two numbers that meet are one type | write (t as i32) - (s16 as i32) (interpreter-checked)"
    );
    // The remedy casts a compound operand's leaves (04 Revision 87); the
    // fix casts it whole, which keeps its u8 arithmetic (rulings ▸
    // Hundred-twenty-sixth round 4).
    assert_eq!(
        refused("w - b * 2"),
        "D-MIXED-TYPES [w - b * 2] w - b * 2 mixes u16 w with u8 b * 2; two numbers that meet are one type | write w - (b as u16) * 2 fix: w - ((b * 2) as u16)"
    );
    assert_eq!(
        refused("b | s"),
        "D-MIXED-TYPES [b | s] b | s mixes u8 b with i8 s; two numbers that meet are one type | write (b as i16) | (s as i16) fix: (b as i16) | (s as i16)"
    );
}

#[test]
fn an_integer_with_fixed_point_is_d_mixed_types() {
    assert_eq!(
        refused("f + b"),
        "D-MIXED-TYPES [f + b] f + b mixes fx f with u8 b; two numbers that meet are one type | write f + (b as fx) (interpreter-checked), or use px"
    );
    assert_eq!(
        refused("p * b"),
        "D-MIXED-TYPES [p * b] p * b mixes px p with u8 b; two numbers that meet are one type | write p * (b as px) fix: p * (b as px)"
    );
    // A fixed-point literal beside an integer cannot become one (04:82).
    assert_eq!(
        refused("s * 0.5"),
        "D-MIXED-TYPES [s * 0.5] s * 0.5 mixes i8 s with fx 0.5; two numbers that meet are one type | write (s as fx) * 0.5 fix: (s as fx) * 0.5"
    );
}

#[test]
fn fixed_point_meets_its_own_type_and_fx_with_px_is_px() {
    assert_eq!(clean("f * f"), "(f * f : fx): fx");
    assert_eq!(clean("f * 0.5"), "(f * 0.5fx : fx): fx");
    assert_eq!(clean("f + p"), "(widen<px>(f) + p : px): px");
    assert_eq!(clean("p < f"), "(p < widen<px>(f) : px): bool");
}

#[test]
fn equality_of_one_non_numeric_type() {
    assert_eq!(clean("ok == ok"), "(ok == ok : bool): bool");
    assert_eq!(clean("mood != mood"), "(mood != mood : Mood): bool");
    // The debug printer names no table or kind, so only the shape.
    assert!(clean("row == row").starts_with("(row == row : "));
    assert!(clean("one == one").starts_with("(one == one : "));
    assert_eq!(clean("d == d"), "(d == d : Dir): bool");
    // An optional beside its value: the value becomes one.
    assert!(clean("wk == one").starts_with("(wk == some<"));
    assert!(clean("wk == none").starts_with("(wk == none : "));
}

#[test]
fn vectors_add_componentwise_and_a_vel2_widens() {
    assert_eq!(clean("v + v"), "(v + v : v2): v2");
    assert_eq!(clean("vel - vel"), "(vel - vel : vel2): vel2");
    assert_eq!(clean("v + vel"), "(v + vel2_v2<v2>(vel) : v2): v2");
    assert_eq!(clean("v +| v"), "(v +| v : v2): v2");
    assert_eq!(clean("v == v"), "(v == v : v2): bool");
}

#[test]
fn a_vector_is_scaled_by_a_scalar() {
    assert_eq!(clean("v * 2"), "(v * 2.0px : v2 by px): v2");
    assert_eq!(clean("2 * v"), "(v * 2.0px : v2 by px): v2");
    assert_eq!(clean("vel / 2"), "(vel / 2.0fx : vel2 by fx): vel2");
    assert_eq!(clean("v * f"), "(v * f : v2 by fx): v2");
    assert_eq!(clean("vel * p"), "(vel2_v2<v2>(vel) * p : v2 by px): v2");
    assert_eq!(
        refused("vel * b"),
        "D-MIXED-TYPES [vel * b] vel * b mixes vel2 vel with u8 b; two numbers that meet are one type | write vel * (b as fx) (interpreter-checked)"
    );
}

#[test]
fn a_vector_beside_the_wrong_operand_is_refused() {
    assert_eq!(
        refused("64 / v"),
        "D-TYPE-MISMATCH [v] expected a number in operand of /, found v2 (v) | divide the vector by the number, v / 64; nothing divides a number by a vector"
    );
    assert_eq!(
        refused("1 - v"),
        "D-TYPE-MISMATCH [1] expected v2 in operand of -, found u8 (1) | write a vector on both sides of -, (1, 1) - v"
    );
    assert_eq!(
        refused("v + b"),
        "D-TYPE-MISMATCH [b] expected v2 in operand of +, found u8 (b) | write a vector on both sides of +, v + (b, b)"
    );
    assert_eq!(
        refused("v * v"),
        "D-TYPE-MISMATCH [v] expected a number in operand of *, found v2 (v) | scale a vector by a number: nothing multiplies or divides two vectors"
    );
}

#[test]
fn a_dir_is_a_unit_v2_under_arithmetic_and_compares_its_tag() {
    assert_eq!(clean("v + d"), "(v + dir_unit<v2>(d) : v2): v2");
    assert_eq!(
        clean("d + d"),
        "(dir_unit<v2>(d) + dir_unit<v2>(d) : v2): v2"
    );
    assert_eq!(
        clean("vel + d"),
        "(vel2_v2<v2>(vel) + dir_unit<v2>(d) : v2): v2"
    );
    assert_eq!(clean("v +| d"), "(v +| dir_unit<v2>(d) : v2): v2");
    assert_eq!(clean("d * 16"), "(dir_unit<v2>(d) * 16.0px : v2 by px): v2");
    assert_eq!(clean("16 * d"), "(dir_unit<v2>(d) * 16.0px : v2 by px): v2");
    assert_eq!(clean("d / 2"), "(dir_unit<v2>(d) / 2.0px : v2 by px): v2");
    assert_eq!(clean("d * f"), "(dir_unit<v2>(d) * f : v2 by fx): v2");
    assert_eq!(
        refused("d * b"),
        "D-MIXED-TYPES [d * b] d * b mixes Dir d with u8 b; two numbers that meet are one type | write d * (b as px) fix: d * (b as px)"
    );
    // A `Dir` is a unit `v2` under `+` and `-` only beside a vector
    // (rulings ▸ Sixtieth round): `d + 1` is refused at the `Dir`, 04:88.
    assert_eq!(
        refused("d + 1"),
        "D-TYPE-MISMATCH [d] expected a number in operand of +, found Dir (d) | + takes no Dir with u8: write a number on both sides"
    );
    assert_eq!(
        refused("1 - d"),
        "D-TYPE-MISMATCH [d] expected a number in operand of -, found Dir (d) | - takes no u8 with Dir: write a number on both sides"
    );
    assert_eq!(
        refused("d +| b"),
        "D-TYPE-MISMATCH [d] expected a number in operand of +|, found Dir (d) | +| takes no Dir with u8: write a number on both sides"
    );
    assert_eq!(
        refused("2 / d"),
        "D-TYPE-MISMATCH [d] expected a number in operand of /, found Dir (d) | / takes no u8 with Dir: scale the direction, d / 2"
    );
}

#[test]
fn a_pair_with_no_row_is_d_type_mismatch() {
    assert_eq!(
        refused("ok * 2"),
        "D-TYPE-MISMATCH [ok] expected a number in operand of *, found bool (ok) | * takes no bool with u8: write a number on both sides"
    );
    assert_eq!(
        refused("mood + 1"),
        "D-TYPE-MISMATCH [mood] expected a number in operand of +, found Mood (mood) | + takes no Mood with u8: write a number on both sides"
    );
    assert_eq!(
        refused("mood < mood"),
        "D-TYPE-MISMATCH [mood] expected a number in operand of <, found Mood (mood) | Mood takes == and != only"
    );
    assert_eq!(
        refused("ok == 1"),
        "D-TYPE-MISMATCH [1] expected bool in operand of ==, found u8 (1) | == takes no bool with u8: compare two values of one type"
    );
    assert_eq!(
        refused("v == vel"),
        "D-TYPE-MISMATCH [vel] expected v2 in operand of ==, found vel2 (vel) | == takes no v2 with vel2: compare two values of one type"
    );
    assert_eq!(
        refused("v % v"),
        "D-TYPE-MISMATCH [v] expected a number in operand of %, found v2 (v) | % takes no v2 with v2: a vector takes + and - with a vector, * and / with a number"
    );
}

#[test]
fn bitwise_operators_and_remainder_take_integers() {
    assert_eq!(clean("b & 0x0F"), "(b & 15u8 : u8): u8");
    assert_eq!(clean("w % 7"), "(w % 7u16 : u16): u16");
    assert_eq!(
        refused("f & 1"),
        "D-TYPE-MISMATCH [f] expected an integer in operand of &, found fx (f) | convert it (as), or change the declaration"
    );
    assert_eq!(
        refused("p % 8"),
        "D-TYPE-MISMATCH [p] expected an integer in operand of %, found px (p) | convert it (as), or change the declaration"
    );
}

#[test]
fn logic_takes_a_bool_on_each_side() {
    assert_eq!(clean("ok && ok"), "(ok && ok : bool): bool");
    assert_eq!(
        refused("ok || b"),
        "D-TYPE-MISMATCH [b] expected bool in operand of ||, found u8 (b) | convert it (as), or change the declaration"
    );
}

#[test]
fn a_shift_keeps_its_values_type_and_takes_an_unsigned_count() {
    assert_eq!(clean("b << 1"), "(b << 1u8 : u8 by u8): u8");
    assert_eq!(clean("w >> b"), "(w >> b : u16 by u8): u16");
    assert_eq!(clean("f << 1"), "(f << 1u8 : fx by u8): fx");
    assert_eq!(
        refused("b << 8"),
        "D-LITERAL-RANGE [8] 8 does not fit a shift count of u8 (max 7) in b << 8 | use a count from 0 to 7: a shift by 8 or more leaves no bits of a u8"
    );
    assert_eq!(
        refused("s >> 9"),
        "D-LITERAL-RANGE [9] 9 does not fit a shift count of i8 (max 7) in s >> 9 | use a count from 0 to 7: a shift by 8 or more leaves only the sign of an i8"
    );
    assert_eq!(
        refused("b << s"),
        "D-TYPE-MISMATCH [s] expected an unsigned integer in count of <<, found i8 (s) | b << (s as u8) (interpreter-checked), or make s unsigned"
    );
    assert_eq!(
        refused("b << f"),
        "D-TYPE-MISMATCH [f] expected an unsigned integer in count of <<, found fx (f) | write round(f) as u8, or f as u8 to floor"
    );
    assert_eq!(
        refused("ok << 1"),
        "D-TYPE-MISMATCH [ok] expected an integer in operand of <<, found bool (ok) | convert it (as), or change the declaration"
    );
}

#[test]
fn a_literal_shifted_by_a_count_that_is_no_constant_needs_its_type() {
    assert_eq!(
        refused("255 << b"),
        "D-ANNOTATION-NEEDED [255] the type of 255 is not known here: 255 << b shifts it by a count that is not a constant | write the literal's type: (255 as u8) << b; bits shifted past that type's width are dropped"
    );
    assert_eq!(
        refused("1.5 << 2"),
        "D-ANNOTATION-NEEDED [1.5] the type of 1.5 is not known here: 1.5 << 2 shifts a fixed-point literal, whose raw bits depend on its type | write the literal's type: (1.5 as fx) << 2; bits shifted past that type's width are dropped"
    );
    // Two literals are exact.
    assert_eq!(into("u16", "1 << 9"), "512u16: u16");
}

#[test]
fn a_division_by_a_constant_zero_is_d_divide_by_zero() {
    assert_eq!(
        refused("b / 0"),
        "D-DIVIDE-BY-ZERO [b / 0] b / 0 divides by zero | divide by a value that is never 0"
    );
    assert_eq!(
        refused("w % 0"),
        "D-DIVIDE-BY-ZERO [w % 0] w % 0 divides by zero | divide by a value that is never 0"
    );
    assert_eq!(
        refused("1 / 0"),
        "D-DIVIDE-BY-ZERO [1 / 0] 1 / 0 divides by zero | divide by a value that is never 0"
    );
}

#[test]
fn literals_alone_fold_exactly() {
    assert_eq!(clean("1 + 2"), "<literal 1 + 2>");
    assert_eq!(into("u8", "1 + 2"), "3u8: u8");
    assert_eq!(into("i8", "2 - 3"), "-1i8: i8");
    assert_eq!(into("u8", "7 / 2"), "3u8: u8");
    assert_eq!(clean("1 < 2"), "true: bool");
    // Fixed point: each literal its nearest 256th, the operation exact.
    assert_eq!(into("fx", "1.0 / 3.0 * 3.0"), "1.0fx: fx");
    assert_eq!(into("fx", "0.1 + 0.1"), "0.203125fx: fx");
    assert_eq!(into("px", "-100.0 - 100.0"), "-200.0px: px");
    assert_eq!(clean("-100.0 - 100.0 < 0.0"), "true: bool");
    // Saturating literals saturate in the smallest type both fit.
    assert_eq!(clean("250 +| 10"), "255u8: u8");
    let p = run(
        &format!("{MORE}var probe: u8 = 200 + 100"),
        ProbeWant::Declared,
    );
    assert_eq!(
        p.diags,
        [
            "D-LITERAL-RANGE [200 + 100] 200 + 100 does not fit u8 (max 255) in probe | use u16 for probe, or write a value up to 255"
        ]
    );
    assert_eq!(
        refused("9223372036854775807 + 1"),
        "D-LITERAL-RANGE [9223372036854775807 + 1] 9223372036854775807 + 1 does not fit 64 bits in literal arithmetic | use smaller values: arithmetic on literals alone is exact within 64 bits"
    );
    assert_eq!(
        refused("5000000000 +| 1"),
        "D-LITERAL-RANGE [5000000000 +| 1] 5000000000 +| 1 does not fit a 32-bit type in saturating literal arithmetic | use values one 32-bit type holds: literals alone saturate in the smallest type holding both"
    );
}

#[test]
fn unary_minus_keeps_a_signed_type_and_refuses_an_unsigned_one() {
    assert_eq!(clean("-s"), "(-s : i8): i8");
    assert_eq!(clean("-f"), "(-f : fx): fx");
    assert_eq!(clean("-1"), "<literal -1>");
    assert_eq!(into("px", "p + -32768.0"), "(p + -32768.0px : px): px");
    assert_eq!(
        refused("-b"),
        "D-NEGATE-UNSIGNED [-b] -b negates an unsigned u8; write the widening out | write -(b as i16) fix: (b as i16)"
    );
    assert_eq!(
        refused("-t"),
        "D-NEGATE-UNSIGNED [-t] -t negates an unsigned u32; write the widening out | a u32 has no wider signed type: rethink the type"
    );
    assert_eq!(
        refused("-ok"),
        "D-TYPE-MISMATCH [ok] expected a number in operand of -, found bool (ok) | - takes no bool: negate a number"
    );
}

#[test]
fn complement_keeps_an_integers_type_and_flips_a_literal_in_its_context() {
    assert_eq!(clean("~b"), "(~b : u8): u8");
    assert_eq!(into("u8", "~0"), "255u8: u8");
    assert_eq!(into("u16", "~0"), "65535u16: u16");
    // Elsewhere exact: `~0` is -1, so `~0 & 0xFF` is 255.
    assert_eq!(into("u8", "~0 & 0xFF"), "255u8: u8");
    assert_eq!(
        refused("~f"),
        "D-TYPE-MISMATCH [f] expected an integer in operand of ~, found fx (f) | convert it (as), or change the declaration"
    );
}

#[test]
fn not_takes_a_bool() {
    assert_eq!(clean("!ok"), "(!ok): bool");
    assert_eq!(
        refused("!b"),
        "D-TYPE-MISMATCH [b] expected bool in operand of !, found u8 (b) | convert it (as), or change the declaration"
    );
}

#[test]
fn a_complemented_literal_takes_its_partners_type_on_either_hand() {
    assert_eq!(clean("b & ~1"), "(b & 254u8 : u8): u8");
    assert_eq!(clean("~0 & b"), "(255u8 & b : u8): u8");
    assert_eq!(clean("b == ~0"), "(b == 255u8 : u8): bool");
}

#[test]
fn a_side_that_cannot_be_typed_alone_is_checked_against_its_partner() {
    // `.member` is reached under the partner's type, on either hand, and
    // the partner is typed first (leaf Ntl6rx built the form; this held
    // its defect while it was not built).
    for value in ["mood == .calm", ".calm == mood"] {
        let p = probe(value, ProbeWant::Nothing);
        assert!(p.diags.is_empty(), "{value}: {:?}", p.diags);
        assert!(p.defects.is_empty(), "{value}: {:?}", p.defects);
        assert!(p.expr.contains("Mood.calm"), "{value}: {}", p.expr);
        assert!(p.expr.ends_with(": bool"), "{value}: {}", p.expr);
        assert!(
            p.tables.contains(&"[mood] Mood".to_owned()),
            "{:?}",
            p.tables
        );
    }
    let p = probe("(1, 2) + v", ProbeWant::Nothing);
    assert!(p.defects.is_empty(), "{:?}", p.defects);
    assert_eq!(p.expr, "(v2(1.0px, 2.0px) + v : v2): v2");
}

#[test]
fn two_sides_that_cannot_be_typed_alone_are_d_annotation_needed() {
    assert_eq!(
        refused(".calm == .mad"),
        "D-ANNOTATION-NEEDED [.calm] the type of .calm is not known here: neither side of .calm == .mad has a type of its own | write the type: let a: T = .calm, then a == .mad"
    );
}

#[test]
fn an_if_of_literals_adapts_to_its_partner() {
    // Rulings ▸ Fifty-ninth round 4.
    assert_eq!(
        clean("w + (if ok { 1 } else { 300 })"),
        "(w + (if ok then 1u16 else 300u16) : u16): u16"
    );
    assert_eq!(
        refused("b + (if ok { 1 } else { 300 })"),
        "D-LITERAL-RANGE [300] 300 does not fit u8 (max 255) in an operand of + | use u16 for an operand of +, or write a value up to 255"
    );
    // An `if` of two types as an operand is D-MIXED-TYPES at the `if`.
    let p = probe("b + (if ok { b } else { w })", ProbeWant::Nothing);
    assert_eq!(p.diags.len(), 1, "{:?}", p.diags);
    assert!(
        p.diags[0].starts_with("D-MIXED-TYPES [if ok { b } else { w }]"),
        "{:?}",
        p.diags
    );
}

#[test]
fn a_range_bound_meets_its_partner_as_plus_does() {
    let p = probe("b..w", ProbeWant::Nothing);
    assert_eq!(
        p.diags,
        [
            "D-MIXED-TYPES [b..w] b..w mixes u8 b with u16 w; two numbers that meet are one type | write (b as u16)..w fix: (b as u16)..w"
        ]
    );
    let p = probe("0..f", ProbeWant::Nothing);
    assert_eq!(
        p.diags,
        [
            "D-TYPE-MISMATCH [f] expected an integer in bound of a range, found fx (f) | write round(f) as u8, or f as u8 to floor"
        ]
    );
}

#[test]
fn an_optional_reference_has_no_arithmetic_row() {
    let p = probe("wk + 1", ProbeWant::Nothing);
    assert_eq!(p.diags.len(), 1, "{:?}", p.diags);
    assert!(
        p.diags[0].starts_with("D-TYPE-MISMATCH [wk]"),
        "{:?}",
        p.diags
    );
}

/// `b op b op … b`, `n` operators, left-nested as the parser builds it.
fn left_chain(first: &str, n: usize, op: &str) -> String {
    let mut s = first.to_owned();
    for _ in 0..n {
        s.push_str(op);
        s.push('b');
    }
    s
}

#[test]
fn a_long_left_chain_is_typed_within_the_stack() {
    // Its left spine is walked by a loop (operands.rs ▸ binary).
    for n in [600, 1000] {
        let p = probe(&left_chain("b", n, " + "), ProbeWant::Nothing);
        assert!(
            p.diags.is_empty() && p.defects.is_empty(),
            "{:?}",
            p.defects
        );
        assert!(p.expr.ends_with(": u8"), "{n}");
    }
}

#[test]
fn a_deep_right_nested_sum_is_typed_within_the_stack() {
    // Each level is a sum and its parentheses, two of the desugarer's
    // 256 levels.
    let n = 125;
    let value = format!("{}b{}", "b + (".repeat(n), ")".repeat(n));
    let p = probe(&value, ProbeWant::Nothing);
    assert!(
        p.diags.is_empty() && p.defects.is_empty(),
        "{:?} {:?}",
        p.diags,
        p.defects
    );
    assert!(p.expr.ends_with(": u8"));
    let value = format!("{}s", "- ".repeat(250));
    let p = probe(&value, ProbeWant::Nothing);
    assert!(
        p.diags.is_empty() && p.defects.is_empty(),
        "{:?}",
        p.defects
    );
}
