//! The elaborator's other wants (design part 12 ▸ Typing: `Bool`,
//! `Integer`, `Unsigned`, `Nothing`), a literal's default, the `if`
//! expression, Unknown (rulings ▸ Fifty-eighth round), the side tables and
//! the stack. The probe is core_elab.rs's.

use ldh_check::core_lang::debug::{Probe, ProbeWant};

use super::core_elab::{run, run_quiet};

fn under(want: ProbeWant, value: &str) -> Probe {
    run(&format!("let probe = {value}"), want)
}

/// The expression, asserting no diagnostic or defect.
fn clean(want: ProbeWant, value: &str) -> String {
    let p = under(want, value);
    assert!(p.diags.is_empty(), "{value}: {:?}", p.diags);
    assert!(p.defects.is_empty(), "{value}: {:?}", p.defects);
    p.expr
}

/// The one diagnostic, asserting the value is Unknown.
fn refused(want: ProbeWant, value: &str) -> String {
    let p = under(want, value);
    assert!(p.defects.is_empty(), "{:?}", p.defects);
    assert_eq!(p.expr, "<unknown>", "{value}");
    assert_eq!(p.diags.len(), 1, "{value}: {:?}", p.diags);
    p.diags[0].clone()
}

#[test]
fn bool_takes_a_bool_only() {
    assert_eq!(clean(ProbeWant::Bool, "ok"), "ok: bool");
    assert_eq!(clean(ProbeWant::Bool, "true"), "true: bool");
    assert_eq!(
        refused(ProbeWant::Bool, "b"),
        "D-TYPE-MISMATCH [b] expected bool in condition of if, found u8 (b) | convert it (as), or change the declaration"
    );
    assert_eq!(
        refused(ProbeWant::Bool, "1"),
        "D-TYPE-MISMATCH [1] expected bool in condition of if, found 1 (1) | convert it (as), or change the declaration"
    );
}

#[test]
fn integer_takes_any_integer_and_a_literal_takes_the_smallest() {
    assert_eq!(clean(ProbeWant::Integer, "300"), "300u16: u16");
    assert_eq!(clean(ProbeWant::Integer, "NEG"), "-1i8: i8");
    assert_eq!(clean(ProbeWant::Integer, "s"), "s: i8");
    assert_eq!(clean(ProbeWant::Integer, "w"), "w: u16");
    assert_eq!(clean(ProbeWant::Integer, "ix"), "index_int<u8>(ix): u8");
    assert_eq!(
        refused(ProbeWant::Integer, "f"),
        "D-TYPE-MISMATCH [f] expected an integer in count of repeat, found fx (f) | write round(f) as u8, or f as u8 to floor"
    );
    assert_eq!(
        refused(ProbeWant::Integer, "1.5"),
        "D-TYPE-MISMATCH [1.5] expected an integer in count of repeat, found fx (1.5) | write an integer: 1.5 rounds to 2"
    );
    assert_eq!(
        refused(ProbeWant::Integer, "ok"),
        "D-TYPE-MISMATCH [ok] expected an integer in count of repeat, found bool (ok) | convert it (as), or change the declaration"
    );
}

#[test]
fn unsigned_takes_an_unsigned_integer() {
    assert_eq!(clean(ProbeWant::Unsigned, "300"), "300u16: u16");
    assert_eq!(clean(ProbeWant::Unsigned, "b"), "b: u8");
    assert_eq!(clean(ProbeWant::Unsigned, "row"), "index_int<u8>(row): u8");
    assert_eq!(
        refused(ProbeWant::Unsigned, "s"),
        "D-TYPE-MISMATCH [s] expected an unsigned integer in count of wait, found i8 (s) | convert it (as), or change the declaration"
    );
    assert_eq!(
        refused(ProbeWant::Unsigned, "NEG"),
        // The probe's count is `wait NEG`'s, worded as wait_counts.rs
        // words it (review rv44).
        "D-LITERAL-RANGE [NEG] NEG does not fit a count of ticks in wait NEG | write a count of 1 or more"
    );
    assert_eq!(
        refused(ProbeWant::Unsigned, "5000000000"),
        "D-LITERAL-RANGE [5000000000] 5000000000 does not fit a count of ticks (max 4294967295) in wait 5000000000 | write a count from 1 to 4294967295"
    );
}

#[test]
fn nothing_leaves_a_literal_waiting_for_its_context() {
    assert_eq!(clean(ProbeWant::Nothing, "300"), "<literal 300>");
    assert_eq!(clean(ProbeWant::Nothing, "1.5"), "<literal 1.5>");
    assert_eq!(clean(ProbeWant::Nothing, "b"), "b: u8");
}

#[test]
fn a_literal_with_no_context_takes_its_default() {
    assert_eq!(clean(ProbeWant::Settled, "3"), "3u8: u8");
    assert_eq!(clean(ProbeWant::Settled, "1.5"), "1.5fx: fx");
    assert_eq!(
        refused(ProbeWant::Settled, "none"),
        "D-ANNOTATION-NEEDED [none] the type of none is not known here: nothing here expects a type | write the type: let w: Walker? = none"
    );
}

#[test]
fn an_if_pushes_its_want_into_each_value() {
    let p = run(
        "var probe: u16 = if ok { b } else { 300 }",
        ProbeWant::Declared,
    );
    assert!(p.diags.is_empty(), "{:?}", p.diags);
    assert_eq!(p.expr, "(if ok then widen<u16>(b) else 300u16): u16");
    // Each value is judged on its own, as a place would judge it.
    let p = run(
        "var probe: u8 = if ok { w } else { 300 }",
        ProbeWant::Declared,
    );
    assert_eq!(p.expr, "<unknown>");
    assert_eq!(
        p.diags,
        [
            "D-NARROWING [var probe: u8 = if ok { w } else { 300 }] assigning u16 (w) to u8 var probe loses bits | write as u8 (interpreter-checked) or as! u8 (wraps); clamp first if it may be out of range: min(w, 255) as u8",
            "D-LITERAL-RANGE [300] 300 does not fit u8 (max 255) in probe | use u16 for probe, or write a value up to 255",
        ]
    );
}

#[test]
fn an_ifs_condition_is_a_bool() {
    let p = run("var probe: u8 = if b { 1 } else { 2 }", ProbeWant::Declared);
    assert_eq!(p.expr, "<unknown>");
    assert_eq!(
        p.diags,
        [
            "D-TYPE-MISMATCH [b] expected bool in condition of if, found u8 (b) | convert it (as), or change the declaration"
        ]
    );
}

#[test]
fn under_nothing_an_ifs_values_meet_in_one_type() {
    let n = ProbeWant::Nothing;
    assert_eq!(
        clean(n, "if ok { b } else { 3 }"),
        "(if ok then b else 3u8): u8"
    );
    // An `if` of literals waits for its context, as one literal does
    // (rulings ▸ Fifty-ninth round 4); with none, the smallest type
    // holding every value.
    assert_eq!(
        clean(n, "if ok { 1 } else { 300 }"),
        "<literal if ok { 1 } else { 300 }>"
    );
    assert_eq!(
        clean(ProbeWant::Settled, "if ok { 1 } else { 300 }"),
        "(if ok then 1u16 else 300u16): u16"
    );
    assert_eq!(
        clean(ProbeWant::Settled, "if ok { 1 } else { 0.5 }"),
        "(if ok then 1.0fx else 0.5fx): fx"
    );
    assert_eq!(
        refused(n, "if ok { b } else { w }"),
        "D-MIXED-TYPES [if ok { b } else { w }] if ok { b } else { w } mixes u8 b with u16 w; two numbers that meet are one type | write if ok { b as u16 } else { w }"
    );
    // The remedy is the `if` written with its casts (08: a remedy is code
    // the reader can write), each value cast as an operator's operand is
    // (mixed_types.rs ▸ casts), marked where a cast may lose.
    assert!(
        refused(n, "if ok { s } else { w }")
            .ends_with("| write if ok { s as i32 } else { w as i32 }")
    );
    assert!(
        refused(n, "if ok { b } else { f }")
            .ends_with("| write if ok { b as fx } else { f } (interpreter-checked), or use px")
    );
    assert_eq!(
        refused(n, "if ok { b } else { ok }"),
        "D-TYPE-MISMATCH [ok] expected u8 in else value of if, found bool (ok) | write ok as u8, or change the declaration"
    );
    assert_eq!(
        refused(n, "if ok { b } else { 300 }"),
        "D-LITERAL-RANGE [300] 300 does not fit u8 (max 255) in else value of if | use u16 for else value of if, or write a value up to 255"
    );
}

#[test]
fn integer_and_unsigned_meet_an_ifs_values_first() {
    assert_eq!(
        clean(ProbeWant::Integer, "if ok { 3 } else { 300 }"),
        "(if ok then 3u16 else 300u16): u16"
    );
}

#[test]
fn an_unknown_name_is_reported_once_and_silences_what_follows() {
    // The resolver reports D-UNKNOWN-NAME; the elaborator adds nothing.
    let p = run("var probe: u8 = nope", ProbeWant::Declared);
    assert_eq!(p.expr, "<unknown>");
    assert!(p.diags.is_empty(), "{:?}", p.diags);
    assert!(p.defects.is_empty(), "{:?}", p.defects);
    // One fault, one error: the `if`'s other value is still judged.
    let p = run(
        "var probe: u8 = if ok { nope } else { 300 }",
        ProbeWant::Declared,
    );
    assert_eq!(p.expr, "<unknown>");
    assert_eq!(p.diags.len(), 1, "{:?}", p.diags);
}

#[test]
fn a_member_read_through_an_optional_is_refused_with_no_defect() {
    // This test was `a_form_this_leaf_does_not_type_is_a_visible_defect`:
    // operators are `operands`' (leaf 3mBbIM), casts and the other
    // expression forms leaf Ntl6rx's (it held a cast's defect until then, a
    // table read as a value until leaf Gq9lnJ typed it, and `any` over an
    // array until rulings ▸ Sixty-seventh round 4 (6)), and last a member
    // read through an optional reference, which waited on flow narrowing
    // until rulings ▸ Seventy-sixth round 1 withdrew narrowing by a test:
    // the elaborator refuses it itself, worded as today's.
    let p = run("var probe: u8 = wk.hp", ProbeWant::Declared);
    assert_eq!(p.expr, "<unknown>");
    assert!(p.defects.is_empty(), "{:?}", p.defects);
    assert_eq!(
        p.diags,
        [
            "D-OPTIONAL-UNCHECKED [wk] wk may be none here (its type is Walker?) | bind it to a local first, since anything may write a field between statements: if let t = wk { … }"
        ]
    );
    assert!(p.tables.iter().any(|t| t.ends_with(" ?")), "{:?}", p.tables);
}

#[test]
fn any_over_an_array_is_typed() {
    let p = run("var probe: bool = any(foes, it > 0)", ProbeWant::Declared);
    assert_eq!(p.expr, "any(foes, (it > 0u8 : u8)): bool");
    assert!(p.defects.is_empty(), "{:?}", p.defects);
}

#[test]
fn the_side_tables_hold_every_cst_node_unknown_included() {
    let p = run(
        "var probe: u16 = if ok { b } else { 300 }",
        ProbeWant::Declared,
    );
    assert_eq!(
        p.tables,
        [
            "[300] 300",
            "[b] -> Item(Var)",
            "[b] u8",
            "[if ok { b } else { 300 }] u16",
            "[ok] -> Item(Var)",
            "[ok] bool",
        ]
    );
    let p = run("var probe: u8 = 300", ProbeWant::Declared);
    assert_eq!(p.tables, ["[300] 300"]);
}

#[test]
fn a_quiet_sink_reports_nothing_and_writes_no_table() {
    let p = run_quiet("var probe: u8 = 300", ProbeWant::Declared, true);
    assert_eq!(p.expr, "<unknown>");
    assert!(p.diags.is_empty(), "{:?}", p.diags);
    assert!(p.tables.is_empty(), "{:?}", p.tables);
    let p = run_quiet("var probe: u16 = b", ProbeWant::Declared, true);
    assert_eq!(p.expr, "widen<u16>(b): u16");
}

/// `if ok { … } else { 1 }` nested `n` deep around `b`.
fn nested_ifs(n: usize) -> String {
    let mut e = "b".to_owned();
    for _ in 0..n {
        e = format!("if ok {{ {e} }} else {{ 1 }}");
    }
    e
}

#[test]
fn a_deep_if_is_typed_within_the_stack() {
    let p = run(
        &format!("var probe: u16 = {}", nested_ifs(250)),
        ProbeWant::Declared,
    );
    assert!(p.diags.is_empty(), "{:?}", p.diags);
    assert!(p.defects.is_empty(), "{:?}", p.defects);
    assert!(p.expr.ends_with(": u16"), "{}", p.expr);
    let p = run(
        &format!("let probe = {}", nested_ifs(250)),
        ProbeWant::Nothing,
    );
    assert!(p.diags.is_empty() && p.defects.is_empty());
}

#[test]
fn a_value_past_the_depth_limit_is_d_nesting_too_deep_once() {
    // 255 parentheses in an `if`'s value: within the parser's limit, one
    // level past the desugarer's.
    let deep = format!("{}b{}", "(".repeat(255), ")".repeat(255));
    let p = run(
        &format!("var probe: u16 = if ok {{ {deep} }} else {{ {deep} }}"),
        ProbeWant::Declared,
    );
    assert_eq!(p.expr, "<unknown>");
    assert!(p.defects.is_empty(), "{:?}", p.defects);
    assert_eq!(p.diags.len(), 1, "{:?}", p.diags);
    assert!(
        p.diags[0].starts_with("D-NESTING-TOO-DEEP [b] b nests deeper than 256 levels | bind an inner part to a let first, or move it into a fn"),
        "{}",
        p.diags[0]
    );
}

/// Rulings ▸ Seventy-eighth round 2: an optional stored where a plain
/// reference is expected may be none, so the elaborator refuses it itself
/// (it was a defect while no ruling said so).
#[test]
fn an_optional_reference_into_a_plain_place_is_unchecked() {
    let p = run("var probe: Walker = wk", ProbeWant::Declared);
    assert_eq!(p.expr, "<unknown>");
    assert!(p.defects.is_empty(), "{:?}", p.defects);
    assert_eq!(
        p.diags,
        [
            "D-OPTIONAL-UNCHECKED [wk] wk may be none here (its type is Walker?) | bind it to a local first, since anything may write a field between statements: if let t = wk { … }"
        ]
    );
}
