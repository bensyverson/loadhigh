//! The elaborator's entry point and `fit` (design part 12 ▸ Typing), over
//! a probe: the value of the last top-level `let`/`var probe` of a
//! program, checked under one `want` (core_lang/elab/debug.rs). This file:
//! literals into places, each implicit conversion, and each refusal
//! `fit` owns. core_elab_wants.rs: the other wants, the `if` expression,
//! Unknown and the side tables.

use ldh_check::core_lang::debug::{Probe, ProbeWant, probe};

/// Declarations every probe can name. `one` is a `Walker` with no
/// initializer: `none` is no `Walker` (03 ▸ Optional references, line 41:
/// only references declared `Kind?` hold none), and the elaborator refuses
/// `var one: Walker = none`, which every probe here once carried.
pub(crate) const DECLS: &str = "record Foe { hp: u8, atk: u8 }
record Other { hp: u8 }
table foe_kinds: Foe (hp, atk) {
  SLIME: 12 5
}
enum Mood { calm, mad }
protocol Hp { hp: u8 }
actor Walker: Hp 8x8 {
  hp: u8 = 3
  wait 1
}
var foes: u8[4] = [0, 0, 0, 0]
var b: u8 = 0
var w: u16 = 0
var s: i8 = 0
var s16: i16 = 0
var f: fx = 0.0
var p: px = 0.0
var ok: bool = false
var v: v2 = (0, 0)
var vel: vel2 = (0, 0)
var ix: foes.Index = 0
var row: foe_kinds.Row = .SLIME
var mood: Mood = .calm
var wk: Walker? = none
var one: Walker
var arr2: u8[2] = [0, 0]
let K = 300
let NEG = -1
";

/// The probe `line` (a top-level `let`/`var probe`) after DECLS, under
/// `want`.
pub(crate) fn run(line: &str, want: ProbeWant) -> Probe {
    run_quiet(line, want, false)
}

pub(crate) fn run_quiet(line: &str, want: ProbeWant, quiet: bool) -> Probe {
    let src = format!("{DECLS}{line}\n");
    let parses = [ldh_syntax::check("t.ldh", &src)];
    assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
    probe(&parses, want, quiet)
}

/// `var probe: <ty> = <value>` under its own annotation.
fn into(ty: &str, value: &str) -> Probe {
    run(&format!("var probe: {ty} = {value}"), ProbeWant::Declared)
}

/// The probe's typed expression, asserting no diagnostic and no defect.
fn clean(ty: &str, value: &str) -> String {
    let p = into(ty, value);
    assert!(p.diags.is_empty(), "{ty} = {value}: {:?}", p.diags);
    assert!(p.defects.is_empty(), "{ty} = {value}: {:?}", p.defects);
    p.expr
}

/// The probe's one diagnostic, asserting its value is Unknown.
fn refused(ty: &str, value: &str) -> String {
    let p = into(ty, value);
    assert!(p.defects.is_empty(), "{:?}", p.defects);
    assert_eq!(p.expr, "<unknown>", "{ty} = {value}");
    assert_eq!(p.diags.len(), 1, "{ty} = {value}: {:?}", p.diags);
    p.diags[0].clone()
}

#[test]
fn an_integer_literal_takes_the_places_type() {
    assert_eq!(clean("u16", "300"), "300u16: u16");
    assert_eq!(clean("i8", "NEG"), "-1i8: i8");
    assert_eq!(clean("fx", "2"), "2.0fx: fx");
    assert_eq!(clean("u32", "70000"), "70000u32: u32");
}

#[test]
fn an_integer_literal_out_of_range_is_d_literal_range() {
    assert_eq!(
        refused("u8", "300"),
        "D-LITERAL-RANGE [300] 300 does not fit u8 (max 255) in probe | use u16 for probe, or write a value up to 255"
    );
    // A folded constant is named as written (part 12 ▸ The sugar table).
    assert_eq!(
        refused("u8", "K"),
        "D-LITERAL-RANGE [K] K does not fit u8 (max 255) in probe | use u16 for probe, or write a value up to 255"
    );
    assert_eq!(
        refused("u8", "NEG"),
        "D-LITERAL-RANGE [NEG] NEG does not fit u8 (max 255) in probe | use i16 for probe, or write a value down to 0"
    );
    assert_eq!(
        refused("fx", "200"),
        "D-LITERAL-RANGE [200] 200 does not fit fx (max 127.996) in probe | use px for probe, or write a value from -128 to 127.996"
    );
}

#[test]
fn a_fixed_point_literal_is_rounded_to_its_type() {
    assert_eq!(clean("fx", "1.5"), "1.5fx: fx");
    assert_eq!(clean("px", "200.25"), "200.25px: px");
    assert_eq!(
        refused("fx", "200.0"),
        "D-LITERAL-RANGE [200.0] 200.0 does not fit fx (max 127.996) in probe | use px for probe, or write a value from -128 to 127.996"
    );
}

#[test]
fn an_inexact_literal_warns_and_stores_its_rounding() {
    let p = into("fx", "0.05");
    assert_eq!(p.expr, "0.05078125fx: fx");
    assert_eq!(
        p.diags,
        [
            "W-INEXACT-LITERAL [0.05] 0.05 is not exact in fx; using 0.05078125 (13/256); neighbor 0.046875 (12/256) | write 0.05078125, the value it stores (ldh fix writes it), or the neighbor if that is what you meant fix: 0.05078125"
        ]
    );
}

#[test]
fn fixed_point_into_an_integer_names_rounding() {
    // Question 213: a literal's remedy is an integer, a value's `round`.
    assert_eq!(
        refused("u8", "1.5"),
        "D-TYPE-MISMATCH [1.5] expected u8 in var probe, found fx (1.5) | write an integer: 1.5 rounds to 2"
    );
    assert_eq!(
        refused("u8", "f"),
        "D-TYPE-MISMATCH [f] expected u8 in var probe, found fx (f) | write round(f) as u8, or f as u8 to floor"
    );
}

#[test]
fn an_integer_widens_into_a_wider_one_of_its_signedness() {
    assert_eq!(clean("u16", "b"), "widen<u16>(b): u16");
    assert_eq!(clean("i16", "s"), "widen<i16>(s): i16");
}

#[test]
fn a_wider_value_is_d_narrowing_at_the_statement() {
    assert_eq!(
        refused("u8", "w"),
        "D-NARROWING [var probe: u8 = w] assigning u16 (w) to u8 var probe loses bits | write as u8 (interpreter-checked) or as! u8 (wraps); clamp first if it may be out of range: min(w, 255) as u8"
    );
    assert_eq!(
        refused("i8", "s16"),
        "D-NARROWING [var probe: i8 = s16] assigning i16 (s16) to i8 var probe loses bits | write as i8 (interpreter-checked) or as! i8 (wraps); clamp first if it may be out of range: clamp(s16, -128, 127) as i8"
    );
    assert_eq!(
        refused("u16", "s"),
        "D-NARROWING [var probe: u16 = s] assigning i8 (s) to u16 var probe loses bits | write as u16 (interpreter-checked) or as! u16 (wraps); clamp first if it may be out of range: max(0, s) as u16"
    );
    assert_eq!(
        refused("fx", "p"),
        "D-NARROWING [var probe: fx = p] assigning px (p) to fx var probe loses bits | write as fx (interpreter-checked) or as! fx (wraps); clamp first if it may be out of range: clamp(p, -128, 127.99609375) as fx"
    );
}

#[test]
fn an_integer_widens_into_any_integer_holding_all_its_values() {
    // Rulings ▸ Fifty-ninth round 1: whatever the signedness.
    assert_eq!(clean("i16", "b"), "widen<i16>(b): i16");
    assert_eq!(clean("i32", "w"), "widen<i32>(w): i32");
    assert_eq!(clean("i32", "ix"), "widen<i32>(index_int<u8>(ix)): i32");
    // A value some of whose values the place cannot hold stays D-NARROWING.
    assert_eq!(
        refused("i16", "w"),
        "D-NARROWING [var probe: i16 = w] assigning u16 (w) to i16 var probe loses bits | write as i16 (interpreter-checked) or as! i16 (wraps); clamp first if it may be out of range: min(w, 32767) as i16"
    );
}

#[test]
fn fx_widens_into_px() {
    assert_eq!(clean("px", "f"), "widen<px>(f): px");
}

#[test]
fn an_integer_value_does_not_become_fixed_point_implicitly() {
    assert_eq!(
        refused("fx", "b"),
        "D-TYPE-MISMATCH [b] expected fx in var probe, found u8 (b) | write b as fx, or change the declaration"
    );
}

#[test]
fn a_bool_into_an_integer_is_fixed_by_an_exact_as() {
    assert_eq!(
        refused("u8", "ok"),
        "D-TYPE-MISMATCH [ok] expected u8 in var probe, found bool (ok) | write ok as u8, or change the declaration fix: ok as u8"
    );
}

#[test]
fn an_index_or_row_reads_as_its_integer() {
    assert_eq!(clean("u8", "ix"), "index_int<u8>(ix): u8");
    assert_eq!(clean("u16", "ix"), "widen<u16>(index_int<u8>(ix)): u16");
    assert_eq!(clean("u8", "row"), "index_int<u8>(row): u8");
}

#[test]
fn a_typed_index_takes_a_literal_in_range_and_nothing_else() {
    assert_eq!(clean("foes.Index", "3"), "3u8: foes.Index");
    assert_eq!(
        refused("foes.Index", "4"),
        "D-LITERAL-RANGE [4] 4 does not fit foes.Index (max 3) in probe | use an index from 0 to 3, or lengthen the array"
    );
    assert_eq!(
        refused("foes.Index", "b"),
        "D-TYPE-MISMATCH [b] expected foes.Index in var probe, found u8 (b) | write b as foes.Index, or change the declaration"
    );
}

#[test]
fn a_row_stands_for_its_record() {
    assert_eq!(clean("Foe", "row"), "row_record<Foe>(row): Foe");
    assert_eq!(
        refused("Other", "row"),
        "D-TYPE-MISMATCH [row] expected Other in var probe, found foe_kinds.Row (row) | write a value of Other, or change the declaration"
    );
}

#[test]
fn a_vel2_widens_into_a_v2_and_not_back() {
    assert_eq!(clean("v2", "vel"), "vel2_v2<v2>(vel): v2");
    assert_eq!(
        refused("vel2", "v"),
        "D-TYPE-MISMATCH [v] expected vel2 in var probe, found v2 (v) | write (v.x as fx, v.y as fx) (interpreter-checked), or change the declaration to v2"
    );
}

#[test]
fn a_reference_becomes_optional_and_conforms_to_its_protocols() {
    assert!(clean("Walker?", "one").starts_with("some<"));
    assert_eq!(clean("Walker?", "wk").split(':').next(), Some("wk"));
    // A kind is its protocols' as it is: a reference, no conversion.
    assert_eq!(clean("Hp", "one").split(':').next(), Some("one"));
}

#[test]
fn none_takes_an_optional_place_only() {
    assert!(clean("Walker?", "none").starts_with("none: Walker?"));
    assert_eq!(
        refused("u8", "none"),
        "D-TYPE-MISMATCH [none] expected u8 in var probe, found none (none) | write a value of u8, or change the declaration"
    );
}

#[test]
fn other_kinds_of_type_are_d_type_mismatch() {
    assert_eq!(
        refused("Mood", "ok"),
        "D-TYPE-MISMATCH [ok] expected Mood in var probe, found bool (ok) | write a value of Mood, or change the declaration"
    );
    assert_eq!(
        refused("u8", "\"hi\""),
        "D-TYPE-MISMATCH [\"hi\"] expected u8 in var probe, found text (\"hi\") | write a value of u8, or change the declaration"
    );
    assert_eq!(
        refused("u8[4]", "arr2"),
        "D-TYPE-MISMATCH [arr2] expected u8[4] in var probe, found u8[2] (arr2) | use an array of the expected length, or change the declaration"
    );
    assert_eq!(clean("Mood", "mood"), "mood: Mood");
}

/// `var probe: <ty> = <value>`, worded as `want`'s site says.
fn at(want: ProbeWant, ty: &str, value: &str) -> Probe {
    run(&format!("var probe: {ty} = {value}"), want)
}

#[test]
fn a_wide_argument_is_d_narrowing_at_the_argument() {
    // Rulings ▸ Fifty-fourth round 6 (question 420): whatever the position.
    let p = at(ProbeWant::Argument, "u8", "w");
    assert_eq!(p.expr, "<unknown>");
    assert_eq!(
        p.diags,
        [
            "D-NARROWING [w] assigning u16 (w) to u8 argument k of take loses bits | write as u8 (interpreter-checked) or as! u8 (wraps); clamp first if it may be out of range: min(w, 255) as u8"
        ]
    );
    let p = at(ProbeWant::Argument, "u8", "300");
    assert_eq!(
        p.diags,
        [
            "D-LITERAL-RANGE [300] 300 does not fit u8 (max 255) in argument k of take | use u16 for argument k of take, or write a value up to 255"
        ]
    );
    let p = at(ProbeWant::Argument, "u16", "b");
    assert_eq!(p.expr, "widen<u16>(b): u16");
}

#[test]
fn a_return_is_named_as_its_callables() {
    let p = at(ProbeWant::Return, "Mood", "ok");
    assert_eq!(
        p.diags,
        [
            "D-TYPE-MISMATCH [ok] expected Mood in return of f, found bool (ok) | write a value of Mood, or change the declaration"
        ]
    );
}

#[test]
fn an_emits_value_fits_its_declared_type_as_an_argument_does() {
    // Rulings ▸ Eighty-first round 4: an `emit` is checked against its
    // event's declaration as a call is, so a value widens, a literal out
    // of range is D-LITERAL-RANGE, and only a value of another type is
    // D-EMIT-MISMATCH. (Until then each value had to have its payload's
    // type exactly, since the payload was inferred from the `emit`s.)
    let p = at(ProbeWant::Emit, "u16", "b");
    assert!(p.diags.is_empty(), "{:?}", p.diags);
    assert_eq!(p.expr, "widen<u16>(b): u16");
    let p = at(ProbeWant::Emit, "u8", "300");
    assert_eq!(p.diags.len(), 1, "{:?}", p.diags);
    assert!(
        p.diags[0].starts_with("D-LITERAL-RANGE [300]"),
        "{:?}",
        p.diags
    );
    let p = at(ProbeWant::Emit, "u8", "1.5");
    assert_eq!(
        p.diags,
        [
            "D-EMIT-MISMATCH [1.5] emit Scored passes a fixed-point literal as value 1; event Scored declares u8 at :40 | pass what event Scored declares, in its order"
        ]
    );
    let p = at(ProbeWant::Emit, "bool", "b");
    assert_eq!(
        p.diags,
        [
            "D-EMIT-MISMATCH [b] emit Scored passes u8 as value 1; event Scored declares bool at :40 | pass what event Scored declares, in its order"
        ]
    );
    assert_eq!(at(ProbeWant::Emit, "u16", "300").expr, "300u16: u16");
    assert_eq!(at(ProbeWant::Emit, "u8", "b").expr, "b: u8");
}
