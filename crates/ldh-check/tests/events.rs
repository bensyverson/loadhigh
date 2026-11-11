//! Events (rulings ▸ Forty-first round 3, question 130): an event needs no
//! declaration; each binder of `on Event(a, b)` takes the type of the
//! matching argument of the event's `emit`s, and `emit`s of one name that
//! disagree in count or type are D-EMIT-MISMATCH at the later one.

use ldh_diag::Diagnostic;

fn checked(src: &str) -> Vec<Diagnostic> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    let parses = [parse];
    ldh_check::check(&parses).diagnostics
}

fn all(src: &str) -> Vec<String> {
    checked(src)
        .iter()
        .map(|d| {
            format!(
                "{}: {} | {} :{}:{}",
                d.code.name(),
                d.message,
                d.remedy.as_deref().unwrap_or(""),
                d.primary.line,
                d.primary.col
            )
        })
        .collect()
}

const HEAD: &str = "game G { target: dmg, edition: 1 }\n";

#[test]
fn a_binder_takes_the_type_of_its_emits_argument_wherever_the_emit_is() {
    let src = format!(
        "{HEAD}scene Play {{\n  on Scored(p) {{ let n: u8 = p }}\n  var won: bool = true\n  emit Scored(won)\n}}\nstart Play\n"
    );
    let got = all(&src);
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(
        got[0].starts_with("D-TYPE-MISMATCH: expected u8 in local n, found bool (p)"),
        "{got:#?}"
    );
}

#[test]
fn emits_that_disagree_in_count_are_refused_at_the_later_one() {
    let src = format!(
        "{HEAD}scene Play {{\n  var a: u8 = 1\n  emit Hit(a)\n  emit Hit(a, a)\n}}\nstart Play\n"
    );
    assert_eq!(
        all(&src),
        vec![
            "D-EMIT-MISMATCH: emit Hit passes 2 values, and the emit at :4 passes 1 value | pass what every emit Hit passes; an event's values take their types from its emits :5:8"
        ]
    );
}

#[test]
fn emits_that_disagree_in_type_are_refused_at_the_later_one() {
    let src = format!(
        "{HEAD}scene Play {{\n  var a: u8 = 1\n  emit Hit(a)\n  emit Hit(true)\n}}\nstart Play\n"
    );
    assert_eq!(
        all(&src),
        vec![
            "D-EMIT-MISMATCH: emit Hit passes bool as value 1, and the emit at :4 passes u8 | pass what every emit Hit passes; an event's values take their types from its emits :5:12"
        ]
    );
}

#[test]
fn emits_that_agree_and_an_event_never_emitted_are_clean() {
    let src = format!(
        "{HEAD}scene Play {{\n  on Hit(p) {{ let n: u8 = p }}\n  on Quiet(q) {{ let m: u8 = q }}\n  var a: u8 = 1\n  emit Hit(a)\n  emit Hit(3)\n}}\nstart Play\n"
    );
    assert_eq!(all(&src), Vec::<String>::new());
}

/// Two typed values must have the same type exactly: a `u8` and a `u16`
/// disagree, though either converts to the other (rv15 M5; 04 Revision 38).
#[test]
fn typed_values_of_two_numeric_types_disagree() {
    let src = format!(
        "{HEAD}var a: u8 = 1\nvar b: u16 = 1\nproc p() {{\n  emit Hit(a)\n  emit Hit(b)\n}}\n"
    );
    assert_eq!(
        all(&src),
        vec![
            "D-EMIT-MISMATCH: emit Hit passes u16 as value 1, and the emit at :5 passes u8 | pass what every emit Hit passes; an event's values take their types from its emits :6:12"
        ]
    );
}

/// A literal agrees only with a type it fits: 300 is no `u8` (rv15 M5).
#[test]
fn a_literal_the_typed_value_cannot_hold_disagrees() {
    let src = format!("{HEAD}var a: u8 = 1\nproc p() {{\n  emit Hit(a)\n  emit Hit(300)\n}}\n");
    assert_eq!(
        all(&src),
        vec![
            "D-EMIT-MISMATCH: emit Hit passes 300 as value 1, and the emit at :4 passes u8 | pass what every emit Hit passes; an event's values take their types from its emits :5:12"
        ]
    );
}

/// The same pair the other way round: the literal came first and set
/// nothing, so the typed value is the later one and is reported (rv15 M4).
#[test]
fn a_typed_value_after_a_literal_it_cannot_hold_disagrees() {
    let src = format!("{HEAD}var a: u8 = 1\nproc p() {{\n  emit Hit(300)\n  emit Hit(a)\n}}\n");
    assert_eq!(
        all(&src),
        vec![
            "D-EMIT-MISMATCH: emit Hit passes u8 as value 1, and the emit at :4 passes 300 | pass what every emit Hit passes; an event's values take their types from its emits :5:12"
        ]
    );
}

/// Literals before and between typed values constrain nothing: the binder
/// is the first typed value's type (rv15 M4).
#[test]
fn literals_around_typed_values_leave_the_binder_its_type() {
    let src = format!(
        "{HEAD}var a: u16 = 1\nproc p() {{\n  emit Hit(1)\n  emit Hit(a)\n  emit Hit(2)\n  emit Hit(a)\n}}\nscene S {{\n  on Hit(n) {{ let k: bool = n }}\n  wait 1\n}}\nstart S\n"
    );
    let got = all(&src);
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(
        got[0].starts_with("D-TYPE-MISMATCH: expected bool in local k, found u16 (n)"),
        "{got:#?}"
    );
}
