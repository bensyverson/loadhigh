//! Rulings ▸ Fortieth round, checker side: `==` and `!=` on a union are
//! D-UNION-EQUALITY, whose remedy offers an `is` test (item 2); a test
//! observable outside a test is D-TEST-ONLY (item 7, question 121); a table
//! column of a union with a payload is D-TABLE-PAYLOAD-UNION (item 13); an
//! enum's or union's name written as a value is D-TYPE-AS-VALUE (item 14).
//! Also `aim`'s signature (review rv12 M3) and a selectively imported
//! `std.sound` member that plays no voice (leaf `0QkMkq`). Names declared
//! twice are fortieth_round_names.rs's.

use ldh_diag::Diagnostic;

fn checked(src: &str) -> Vec<Diagnostic> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    let parses = [parse];
    ldh_check::check(&parses).diagnostics
}

/// Each diagnostic as `CODE: message`.
fn all(src: &str) -> Vec<String> {
    checked(src)
        .iter()
        .map(|d| format!("{}: {}", d.code.name(), d.message))
        .collect()
}

fn of(src: &str, code: &str) -> Vec<Diagnostic> {
    checked(src)
        .into_iter()
        .filter(|d| d.code.name() == code)
        .collect()
}

#[track_caller]
fn clean(src: &str) {
    assert_eq!(all(src), Vec::<String>::new(), "{src}");
}

const ACT: &str = "union Act { Idle, Move(by: i8) }\nenum Mood { calm, cross }\n";

fn proc_(body: &str) -> String {
    format!("{ACT}proc p(a: Act, b: Act, m: Mood) {{\n{body}}}\n")
}

// ---- item 2: == and != on a union ------------------------------------------

#[test]
fn a_union_compared_with_a_bare_variant_is_union_equality() {
    let src = proc_("  if a == .Idle {\n  }\n");
    let ds = of(&src, "D-UNION-EQUALITY");
    assert_eq!(ds.len(), 1, "{:?}", all(&src));
    assert_eq!(
        ds[0].message,
        "a == .Idle compares union Act with ==; a union is tested with is or match"
    );
    assert_eq!(
        ds[0].remedy.as_deref(),
        Some("write a is .Idle, or match on a to read its payload")
    );
    assert_eq!(all(&src).len(), 1, "{:?}", all(&src));
}

#[test]
fn not_equal_on_a_union_offers_a_negated_is_test() {
    let src = proc_("  if a != Act.Move {\n  }\n");
    let ds = of(&src, "D-UNION-EQUALITY");
    assert_eq!(ds.len(), 1, "{:?}", all(&src));
    assert_eq!(
        ds[0].remedy.as_deref(),
        Some("write !(a is .Move), or match on a to read its payload")
    );
    assert!(of(&src, "D-ARG-COUNT").is_empty(), "{:?}", all(&src));
}

#[test]
fn two_union_values_compared_offer_the_is_form() {
    let src = proc_("  if a == b {\n  }\n");
    let ds = of(&src, "D-UNION-EQUALITY");
    assert_eq!(ds.len(), 1, "{:?}", all(&src));
    assert_eq!(
        ds[0].remedy.as_deref(),
        Some("write a is .Variant, or match on a to read its payload")
    );
}

#[test]
fn a_variant_on_the_left_of_a_union_is_union_equality() {
    let src = proc_("  if .Move == a {\n  }\n");
    assert_eq!(of(&src, "D-UNION-EQUALITY").len(), 1, "{:?}", all(&src));
    assert!(of(&src, "D-ARG-COUNT").is_empty(), "{:?}", all(&src));
}

#[test]
fn an_enum_compared_with_equals_stays_clean() {
    clean(&proc_("  if m == .calm {\n  }\n  if a is .Move {\n  }\n"));
}

// ---- item 7: D-TEST-ONLY ---------------------------------------------------

#[test]
fn shown_played_and_scroll_y_at_outside_a_test_are_test_only() {
    let src = "sfx bloop\nproc p() {\n  let s: bool = shown(\"HI\")\n  let q: bool = played(bloop)\n  let y: u8 = scroll_y_at(3)\n}\n";
    let ds = of(src, "D-TEST-ONLY");
    let msgs: Vec<&str> = ds.iter().map(|d| d.message.as_str()).collect();
    assert_eq!(
        msgs,
        vec![
            "shown is read only in a test block",
            "played is read only in a test block",
            "scroll_y_at is read only in a test block",
        ],
        "{:?}",
        all(src)
    );
    assert_eq!(
        ds[0].remedy.as_deref(),
        Some("move the expect into a test, or keep the value in a var the test reads")
    );
}

#[test]
fn test_observables_inside_a_test_are_clean() {
    clean(
        "scene S {\n  wait 1\n}\nstart S\ntest T \"reads\" {\n  expect shown(\"HI\")\n  expect scroll_x_at(3) == 0\n}\n",
    );
}

// ---- item 13: a table column of a union with a payload ---------------------

#[test]
fn a_table_column_of_a_payload_union_is_refused_at_the_column() {
    let src = format!("{ACT}record R {{ a: Act }}\ntable rows: R (a) {{ ONE: .Idle }}\n");
    let ds = of(&src, "D-TABLE-PAYLOAD-UNION");
    assert_eq!(ds.len(), 1, "{:?}", all(&src));
    assert_eq!(
        ds[0].message,
        "column a of table rows is Act, a union with a payload, which a table may not hold"
    );
    assert_eq!(ds[0].primary.line, 4);
    assert_eq!(all(&src).len(), 1, "{:?}", all(&src));
}

#[test]
fn a_table_column_of_a_payload_free_union_stays_clean() {
    clean("union Go { Stop, Run }\nrecord R { g: Go }\ntable rows: R (g) { ONE: .Run }\n");
}

// ---- item 14: an enum's or union's name as a value -------------------------

#[test]
fn an_enums_name_as_a_value_is_type_as_value() {
    let src = format!("{ACT}proc p() {{\n  let x: u8 = Mood\n}}\n");
    let ds = of(&src, "D-TYPE-AS-VALUE");
    assert_eq!(ds.len(), 1, "{:?}", all(&src));
    assert_eq!(ds[0].message, "Mood is the enum Mood, a type, not a value");
    assert_eq!(
        ds[0].remedy.as_deref(),
        Some("write one of its members, Mood.calm")
    );
}

#[test]
fn a_unions_name_as_a_value_is_type_as_value() {
    let src = format!("{ACT}proc p() {{\n  var x: Act = Act\n}}\n");
    let ds = of(&src, "D-TYPE-AS-VALUE");
    assert_eq!(ds.len(), 1, "{:?}", all(&src));
    assert_eq!(ds[0].message, "Act is the union Act, a type, not a value");
    assert_eq!(
        ds[0].remedy.as_deref(),
        Some("write one of its variants, Act.Idle")
    );
}

#[test]
fn an_enums_name_as_a_qualifier_or_a_type_stays_clean() {
    clean(&format!(
        "{ACT}proc p() {{\n  let x: Mood = Mood.calm\n  let y = x as u8\n  let z = 1 as Mood\n}}\n"
    ));
}

// ---- rv12 M3: aim's signature -----------------------------------------------

#[test]
fn aim_takes_four_arguments() {
    let src = "fn f(a: v2, b: v2) -> vel2 {\n  return aim(a, b, 1)\n}\n";
    let ds = of(src, "D-ARG-COUNT");
    assert_eq!(ds.len(), 1, "{:?}", all(src));
    assert!(ds[0].message.contains("dirs"), "{:?}", all(src));
}

#[test]
fn aim_with_four_arguments_is_a_vel2() {
    clean("fn f(a: v2, b: v2) -> u8 {\n  return angle_of(aim(a, b, 1.5, 256))\n}\n");
    let src = "fn f(a: v2, b: v2) {\n  let v: bool = aim(a, b, 1, 16)\n}\n";
    assert_eq!(of(src, "D-TYPE-MISMATCH").len(), 1, "{:?}", all(src));
}

// ---- 0QkMkq: a selectively imported member that plays no voice -------------

#[test]
fn a_selectively_imported_master_call_stays_silent() {
    clean("use std.sound { master }\nscene Title {\n  master(7, 7)\n  loop { yield }\n}\n");
}
