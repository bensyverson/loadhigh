//! Leaf `RZoSi3`: a table's rows as an enum's members. Rulings ▸
//! Forty-ninth round 19 (question 300): a `match` on a row is written as an
//! enum's, `foe_kinds.SLIME` anywhere and `.SLIME` where a row is
//! expected, and is exhaustive over the rows; an unknown row name is
//! refused as an unknown enum member is. Fiftieth round 5 (question 333):
//! a row compared with an integer literal is refused.

const TABLES: &str = "record Foe { hp: u8, atk: u8 }
table foe_kinds: Foe (hp, atk) {
  SLIME: 12 5
  BAT: 9 6
  GHOST: 1 1
}
table bosses: Foe (hp, atk) {
  OGRE: 90 9
}
enum Mood { calm, mad }
var flag: bool = false
";

/// TABLES' line count; a body's lines are counted from the line after.
const TABLE_LINES: u32 = 11;

fn parse_ok(src: &str) -> ldh_syntax::Parse {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    parse
}

/// `body` inside `proc q(r: foe_kinds.Row, m: Mood) { … }` after TABLES;
/// the body's first line is 2.
fn in_proc(body: &str) -> String {
    format!("{TABLES}proc q(r: foe_kinds.Row, m: Mood) {{\n{body}}}\n")
}

/// Each diagnostic as `CODE :line message | remedy`.
fn report(body: &str) -> Vec<String> {
    ldh_check::check(&[parse_ok(&in_proc(body))])
        .diagnostics
        .iter()
        .map(|d| {
            format!(
                "{} :{} {} | {}",
                d.code.name(),
                d.primary.line - TABLE_LINES,
                d.message,
                d.remedy.as_deref().unwrap_or("")
            )
        })
        .collect()
}

#[track_caller]
fn clean(body: &str) {
    assert_eq!(report(body), Vec::<String>::new(), "{body}");
}

// ---- question 300: a match on a row ------------------------------------------------

#[test]
fn a_match_naming_every_row_either_way_is_clean() {
    clean(
        "  match r {\n    foe_kinds.SLIME => { flag = true }\n    .BAT => { flag = false }\n    foe_kinds.GHOST => { }\n  }\n",
    );
    clean("  match r {\n    .SLIME => { }\n    _ => { }\n  }\n");
    clean("  match r {\n    k => { flag = k == foe_kinds.BAT }\n  }\n");
}

#[test]
fn a_match_missing_a_row_is_not_exhaustive() {
    assert_eq!(
        report("  match r {\n    foe_kinds.SLIME => { }\n    .BAT => { }\n  }\n"),
        [
            "D-MATCH-NOT-EXHAUSTIVE :2 match on foe_kinds.Row misses GHOST | add the arms (fix inserts them with empty bodies)"
        ]
    );
}

#[test]
fn an_unknown_row_in_an_arm_is_an_unknown_name() {
    assert_eq!(
        report(
            "  match r {\n    foe_kinds.SLIME => { }\n    .BAT => { }\n    foe_kinds.GHOST => { }\n    .GOHST => { }\n  }\n"
        ),
        [
            "D-UNKNOWN-NAME :6 foe_kinds.GOHST is not declared; nearest: foe_kinds.GHOST | declare it, or fix the spelling"
        ]
    );
    let got = report(
        "  match r {\n    foe_kinds.SLIME => { }\n    foe_kinds.BAT => { }\n    foe_kinds.GHOST => { }\n    foe_kinds.NOPE => { }\n  }\n",
    );
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(
        got[0].starts_with("D-UNKNOWN-NAME :6 foe_kinds.NOPE is not declared"),
        "{got:#?}"
    );
}

#[test]
fn another_tables_row_in_an_arm_is_a_mismatch() {
    let got = report(
        "  match r {\n    bosses.OGRE => { }\n    .SLIME => { }\n    .BAT => { }\n    .GHOST => { }\n  }\n",
    );
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(got[0].starts_with("D-TYPE-MISMATCH :3"), "{got:#?}");
}

#[test]
fn a_bare_row_name_in_an_arm_is_a_bare_member() {
    let got = report("  match r {\n    SLIME => { }\n    _ => { }\n  }\n");
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(got[0].starts_with("D-BARE-MEMBER :3"), "{got:#?}");
}

#[test]
fn a_dotted_row_where_a_row_is_expected_is_that_row() {
    clean("  let a: foe_kinds.Row = .BAT\n  var b = foe_kinds.SLIME\n  b = .GHOST\n");
    clean("  if r == .BAT { }\n");
}

#[test]
fn an_unknown_row_name_is_refused_anywhere() {
    assert_eq!(
        report("  let a: foe_kinds.Row = .NOPE\n"),
        ["D-UNKNOWN-NAME :2 foe_kinds.NOPE is not declared | declare it, or fix the spelling"]
    );
    assert_eq!(
        report("  let a = foe_kinds.BATT\n"),
        [
            "D-UNKNOWN-NAME :2 foe_kinds.BATT is not declared; nearest: foe_kinds.BAT | declare it, or fix the spelling"
        ]
    );
}

// ---- question 333: a row compared with an integer literal ---------------------------

#[test]
fn a_row_compared_with_an_integer_literal_is_refused() {
    let got = report("  if r == 1 { }\n");
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(
        got[0].starts_with(
            "D-TYPE-MISMATCH :2 expected foe_kinds.Row in a comparison with r, found 1"
        ),
        "{got:#?}"
    );
    // Since leaf `6NHnRu` (review rv28 F9) the remedy keeps the operator
    // and names the row the literal numbers, from 0; it named the first
    // row, `r == foe_kinds.SLIME`, whatever the literal and operator.
    assert!(
        got[0].ends_with(
            "| compare the number, r as u8 == 1, or the row it numbers, r == foe_kinds.BAT"
        ),
        "{got:#?}"
    );
    let got = report("  flag = 2 != r\n");
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(got[0].starts_with("D-TYPE-MISMATCH :2"), "{got:#?}");
}

/// One mistake, one report: a literal no row's integer holds is this
/// mismatch only, not D-LITERAL-RANGE too.
#[test]
fn a_row_compared_with_a_literal_past_its_integer_reports_once() {
    let got = report("  if r == 300 { }\n");
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(got[0].starts_with("D-TYPE-MISMATCH :2"), "{got:#?}");
}

#[test]
fn a_row_compared_with_a_row_or_a_cast_number_is_clean() {
    clean("  if r == foe_kinds.BAT { }\n  if r as u8 == 1 { }\n  if r != .GHOST { }\n");
}
